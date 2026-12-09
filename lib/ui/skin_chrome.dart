import 'dart:async';
import 'dart:io';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../device.dart';
import '../l10n/l10n.dart';
import '../skins/skin.dart';
import '../window_frame.dart';
import 'app_icons.dart';
import 'glass_look.dart';
import 'motion.dart';
import 'skin_paint.dart';
import 'theme.dart';

/// The app's name drawn as a skin's logo says: a badge with the play
/// triangle and the name in the skin's letters.
class SkinWordmark extends StatelessWidget {
  const SkinWordmark({super.key, required this.skin, required this.name, this.showName = true});
  final Skin skin;
  final String name;
  final bool showName;

  @override
  Widget build(BuildContext context) {
    final logo = skin.logo;
    final colors = context.colors;
    final size = logo.size ?? 22;
    final badge = SizedBox(
      width: 30,
      height: 30,
      child: SkinBox(
        surface: logo.badge ?? SkinSurfaceDefaults.badge(colors.primary),
        radius: 15,
        child: Icon(AppIcons.playFill, color: logo.badgeIcon ?? colors.onPrimary, size: 18),
      ),
    );
    if (!showName) return badge;
    final style = TextStyle(
      fontFamily: logo.font ?? skin.displayFont,
      fontFamilyFallback: const ['Noto Sans CJK SC'],
      fontSize: size,
      height: 1,
      fontWeight: FontWeight.w700,
      color: colors.onSurface,
      shadows: [
        if (logo.shadow case final c?) Shadow(color: c, offset: const Offset(0, 1.5)),
        if (logo.glow case final c?) Shadow(color: c, blurRadius: 10),
      ],
    );
    final text = logo.text ?? name;
    Widget word = Text(text, style: style);
    if (logo.fill.isNotEmpty) {
      word = ShaderMask(
        blendMode: BlendMode.srcIn,
        shaderCallback: (bounds) {
          final layer = logo.fill.last;
          return switch (layer) {
            LinearPaint() => layer.gradient.createShader(bounds),
            RadialPaint(:final colors, :final stops) =>
              RadialGradient(colors: colors, stops: stops).createShader(bounds),
            SolidPaint(:final color) => LinearGradient(colors: [color, color]).createShader(bounds),
            _ => const LinearGradient(colors: [Colors.white, Colors.white]).createShader(bounds),
          };
        },
        child: word,
      );
    }
    if (logo.stroke case final stroke?) {
      word = Stack(children: [
        Text(text,
            style: style.copyWith(
              shadows: const [],
              foreground: Paint()
                ..style = PaintingStyle.stroke
                ..strokeWidth = 1.2
                ..color = stroke,
            )),
        word,
      ]);
    }
    return Row(mainAxisSize: MainAxisSize.min, children: [badge, const SizedBox(width: 10), word]);
  }
}

abstract final class SkinSurfaceDefaults {
  static final _badges = <Color, SkinSurface>{};

  /// The plain badge of skins that do not draw one: the accent, with a shine.
  static SkinSurface badge(Color accent) =>
      _badges.putIfAbsent(accent, () => SkinSurface.solid(accent, gloss: 0.5));
}

/// The title bar a skin draws, with minimise, maximise and close at the
/// right. Dragging it moves the window and a double click maximises it;
/// on Windows the system does both from the caption area reported to it,
/// which keeps snapping and Windows 11's snap layouts.
class SkinTitleBarView extends StatefulWidget {
  const SkinTitleBarView(
      {super.key,
      required this.bar,
      required this.title,
      this.menuBar,
      this.menus,
      this.onShowMenus});
  final SkinTitleBar bar;
  final String title;

  /// With the menu bar hidden, a button beside the window buttons shows it,
  /// so the menus stay one click away and not only behind Alt.
  final VoidCallback? onShowMenus;

  /// With the title bar hidden, the menu bar takes its place: [menus] are
  /// drawn where the title was, in [menuBar]'s colours and height, and the
  /// window buttons sit beside them.
  final SkinMenuBar? menuBar;
  final Widget? menus;

  @override
  State<SkinTitleBarView> createState() => _SkinTitleBarViewState();
}

class _SkinTitleBarViewState extends State<SkinTitleBarView> {
  final _minimize = GlobalKey();
  final _maximize = GlobalKey();
  final _close = GlobalKey();
  final _showMenus = GlobalKey();

  /// The title bar whose caption Windows has, so one going away takes the
  /// caption away only when no newer title bar has reported since.
  static Object? _captionOwner;

  @override
  void dispose() {
    SkinMenuBarView.menusAbove.removeListener(_report);
    _AfterLayout.remove(_report);
    if (_captionOwner == this) {
      _captionOwner = null;
      if (WindowFrame.reportsCaption) WindowFrame.setCaption(height: 0);
    }
    super.dispose();
  }

  Rect? _rectOf(GlobalKey key) {
    final box = key.currentContext?.findRenderObject();
    if (box is! RenderBox || !box.hasSize) return null;
    return box.localToGlobal(Offset.zero) & box.size;
  }

  final _self = GlobalKey();

  @override
  void initState() {
    super.initState();
    SkinMenuBarView.menusAbove.addListener(_report);
    _AfterLayout.add(_report);
  }

  void _report() {
    if (!WindowFrame.reportsCaption || !mounted) return;
    final max = _rectOf(_maximize);
    // A menu bar drawn above the title bar is part of the caption, except
    // where its menus are.
    final bottom = _rectOf(_self)?.bottom ?? widget.bar.height;
    _captionOwner = this;
    WindowFrame.setCaption(
      height: bottom,
      maximizeButton: max,
      interactive: [
        _rectOf(_minimize),
        _rectOf(_close),
        _rectOf(_showMenus),
        SkinMenuBarView.menusAbove.value
      ].nonNulls.toList(),
    );
  }

  @override
  Widget build(BuildContext context) {
    final bar = widget.bar;
    return ValueListenableBuilder(
      valueListenable: WindowFrame.active,
      builder: (context, active, _) {
        final merged = widget.menuBar;
        final surface = merged != null
            ? merged.surface ?? bar.surface
            : active
                ? bar.surface
                : bar.inactive ?? bar.surface;
        final height =
            merged == null ? bar.height : math.max(merged.height, bar.buttonSize.height + 4);
        final text = active ? bar.text : bar.inactiveText ?? bar.text.withValues(alpha: 0.6);
        Widget title = Text(widget.title,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: TextStyle(color: text, fontSize: 13, fontWeight: FontWeight.w700));
        if (bar.titlePlate case final plate?) {
          title = ColoredBox(
              color: plate,
              child: Padding(padding: const EdgeInsets.symmetric(horizontal: 8), child: title));
        }
        // Seeing the desktop, the title glows as on Windows 7's glass.
        title = GlassPlate(surface: surface, child: title);
        if (systemButtonsIn(bar)) {
          // The system's buttons sit at the left, in the room left for them.
          final mac = macButtonsIn(bar);
          return _frame(
              surface,
              mac.height,
              Row(children: [
                SizedBox(width: mac.room),
                if (bar.icon)
                  GlassPlate(
                      surface: surface, child: Icon(AppIcons.playFill, size: 16, color: text)),
                const SizedBox(width: 8),
                Expanded(
                    child: bar.align == 'center'
                        ? Center(child: title)
                        : Align(alignment: AlignmentDirectional.centerStart, child: title)),
                SizedBox(width: bar.align == 'center' ? mac.room : 8),
              ]));
        }
        final minimize = _WindowButton(
            key: _minimize,
            bar: bar,
            icon: _Glyph.minimize,
            label: tr('Minimize'),
            onPressed: WindowFrame.minimize);
        final maximize = ValueListenableBuilder(
          valueListenable: WindowFrame.maximized,
          builder: (context, maximized, _) => ValueListenableBuilder(
            valueListenable: WindowFrame.maximizeButton,
            builder: (context, state, _) => _WindowButton(
              key: _maximize,
              bar: bar,
              icon: maximized ? _Glyph.restore : _Glyph.maximize,
              label: maximized ? tr('Restore') : tr('Maximize'),
              onPressed: WindowFrame.toggleMaximize,
              forced: state,
            ),
          ),
        );
        final close = _WindowButton(
            key: _close,
            bar: bar,
            icon: _Glyph.close,
            label: tr('Close'),
            close: true,
            onPressed: WindowFrame.close);
        final gap = SizedBox(width: bar.buttonsLeft ? 7 : 2);
        final showMenus = switch (widget.onShowMenus) {
          final onPressed? => [
              GlassPlate(
                  surface: surface,
                  child: _ShowMenusButton(
                      key: _showMenus, bar: bar, color: text, onPressed: onPressed)),
              const SizedBox(width: 6),
            ],
          null => const <Widget>[],
        };
        // Pointing at any of them shows the signs on all three, as on the
        // desktops these buttons come from.
        final buttons = MouseRegion(
          onEnter: (_) => _WindowButton.group.value = true,
          onExit: (_) => _WindowButton.group.value = false,
          child: GlassPlate(
              surface: surface,
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: bar.buttonsLeft
                    ? [close, gap, minimize, gap, maximize]
                    : [minimize, gap, maximize, gap, close],
              )),
        );
        final appIcon = [
          const SizedBox(width: 6),
          GlassPlate(surface: surface, child: Icon(AppIcons.playFill, size: 16, color: text)),
        ];
        final menus = widget.menus;
        // Close at the left, the other two at the right.
        final split = [
          GlassPlate(
              surface: surface,
              child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [minimize, const SizedBox(width: 4), maximize]))
        ];
        if (bar.buttonsSplit) {
          return _frame(
              surface,
              height,
              menus != null
                  ? Row(children: [
                      const SizedBox(width: 8),
                      GlassPlate(surface: surface, child: close),
                      const SizedBox(width: 8),
                      Expanded(child: menus),
                      ...split,
                      const SizedBox(width: 8)
                    ])
                  : Row(children: [
                      const SizedBox(width: 8),
                      GlassPlate(surface: surface, child: close),
                      const SizedBox(width: 4),
                      Expanded(
                          child: bar.align == 'center'
                              ? Center(child: title)
                              : Align(alignment: AlignmentDirectional.centerStart, child: title)),
                      const SizedBox(width: 4),
                      ...showMenus,
                      ...split,
                      const SizedBox(width: 8),
                    ]));
        }
        final row = menus != null
            ? Row(
                children: bar.buttonsLeft
                    ? [
                        const SizedBox(width: 9),
                        buttons,
                        const SizedBox(width: 6),
                        Expanded(child: menus)
                      ]
                    : [Expanded(child: menus), buttons, const SizedBox(width: 3)])
            : bar.buttonsLeft
                ? Row(children: [
                    const SizedBox(width: 9),
                    buttons,
                    const SizedBox(width: 6),
                    ...showMenus,
                    if (bar.icon) ...appIcon,
                    const SizedBox(width: 8),
                    Expanded(
                        child: bar.align == 'center'
                            ? Center(child: title)
                            : Align(alignment: AlignmentDirectional.centerStart, child: title)),
                    // Balances the buttons so a centred title sits in the middle.
                    if (bar.align == 'center') SizedBox(width: bar.buttonSize.width * 3 + 23),
                  ])
                : Row(children: [
                    if (bar.icon) ...appIcon,
                    const SizedBox(width: 8),
                    Expanded(
                        child: bar.align == 'center'
                            ? Center(child: title)
                            : Align(alignment: AlignmentDirectional.centerStart, child: title)),
                    ...showMenus,
                    buttons,
                    const SizedBox(width: 3),
                  ]);
        return _frame(surface, height, row);
      },
    );
  }

  Widget _frame(SkinSurface surface, double height, Widget row) => GestureDetector(
        behavior: HitTestBehavior.opaque,
        // On Windows the system moves the window from the caption itself.
        onPanStart: Platform.isWindows ? null : (_) => unawaited(WindowFrame.startDrag()),
        onDoubleTap: Platform.isWindows ? null : () => unawaited(WindowFrame.toggleMaximize()),
        // The buttons and title repaint in a layer of their own, not
        // with the bar's surface under them.
        child: SizedBox(
            key: _self,
            height: height,
            child: SkinBox(surface: surface, child: RepaintBoundary(child: row))),
      );
}

/// Shows the hidden menu bar: drawn plainly in the title's colour, the
/// size of a window button, with its name as tooltip and spoken label.
class _ShowMenusButton extends StatelessWidget {
  const _ShowMenusButton(
      {super.key, required this.bar, required this.color, required this.onPressed});
  final SkinTitleBar bar;
  final Color color;
  final VoidCallback onPressed;

  @override
  Widget build(BuildContext context) {
    final label = tr('Show the menu bar');
    return Tooltip(
      message: label,
      child: Semantics(
        button: true,
        label: label,
        excludeSemantics: true,
        child: InkWell(
          onTap: onPressed,
          borderRadius: BorderRadius.circular(4),
          child: SizedBox(
            // At least 24 px each way (WCAG 2.5.8).
            width: math.max(bar.buttonSize.width, 24),
            height: math.max(bar.buttonSize.height, 24),
            // Filled: the bars stay as clear as the window buttons' glyphs.
            child: Icon(AppIcons.listFill, size: 16, color: color),
          ),
        ),
      ),
    );
  }
}

/// Runs its callbacks at the end of every frame, once layout is done, so
/// the rects reported to Windows follow the layout even when it moves
/// without a rebuild: the window resized or its frame changed, text laid
/// out again in a font that finished loading.
abstract final class _AfterLayout {
  static final _callbacks = <VoidCallback>{};
  static bool _registered = false;

  static void add(VoidCallback callback) {
    _callbacks.add(callback);
    if (_registered) return;
    _registered = true;
    WidgetsBinding.instance.addPersistentFrameCallback((_) {
      for (final callback in _callbacks.toList()) {
        if (_callbacks.contains(callback)) callback();
      }
    });
  }

  static void remove(VoidCallback callback) => _callbacks.remove(callback);
}

enum _Glyph { minimize, maximize, restore, close }

class _WindowButton extends StatefulWidget {
  const _WindowButton(
      {super.key,
      required this.bar,
      required this.icon,
      required this.label,
      required this.onPressed,
      this.close = false,
      this.forced});

  /// Whether the pointer is over the window buttons, any of them.
  static final group = ValueNotifier(false);

  final SkinTitleBar bar;
  final _Glyph icon;
  final Future<void> Function() onPressed;
  final bool close;

  /// The state Windows reports for the maximise button, which it owns.
  final WindowButtonState? forced;

  /// What the button does, for its tooltip and screen readers.
  final String label;

  @override
  State<_WindowButton> createState() => _WindowButtonState();
}

class _WindowButtonState extends State<_WindowButton> {
  @override
  void initState() {
    super.initState();
    _WindowButton.group.addListener(_changed);
  }

  @override
  void dispose() {
    _WindowButton.group.removeListener(_changed);
    super.dispose();
  }

  void _changed() {
    if (mounted && widget.bar.glyphsOnHover) setState(() {});
  }

  bool _hover = false;
  bool _pressed = false;

  @override
  Widget build(BuildContext context) {
    final bar = widget.bar;
    final forced = widget.forced ?? WindowButtonState.none;
    final hovered = _hover || forced == WindowButtonState.hover;
    final pressed = _pressed || forced == WindowButtonState.pressed;
    final base = switch (widget.icon) {
      _ when widget.close => bar.closeButton ?? bar.button,
      _Glyph.minimize => bar.minimizeButton ?? bar.button,
      _Glyph.maximize || _Glyph.restore => bar.maximizeButton ?? bar.button,
      _ => bar.button,
    };
    final surface = base?.forState(hovered: hovered, pressed: pressed);
    final size = bar.buttonSize;
    final button = MouseRegion(
      onEnter: (_) => setState(() => _hover = true),
      onExit: (_) => setState(() {
        _hover = false;
        _pressed = false;
      }),
      child: GestureDetector(
        onTapDown: (_) => setState(() => _pressed = true),
        onTapCancel: () => setState(() => _pressed = false),
        onTap: () {
          setState(() => _pressed = false);
          unawaited(widget.onPressed());
        },
        child: SizedBox(
          width: size.width,
          height: size.height,
          child: SkinBox(
            surface: surface,
            child: DecoratedBox(
              // Without a skinned button, a plain wash shows the pointer.
              decoration: BoxDecoration(
                  color: surface != null || !(hovered || pressed)
                      ? null
                      : (widget.close
                          ? const Color(0xFFE81123)
                          : bar.buttonIcon.withValues(alpha: pressed ? 0.2 : 0.1))),
              child: bar.glyphsOnHover
                  ? (hovered || pressed || _WindowButton.group.value
                      ? CustomPaint(
                          painter: _GlyphPainter(
                              widget.icon, bar.buttonIcon.withValues(alpha: 0.75), small: true))
                      : null)
                  : CustomPaint(
                      painter: _GlyphPainter(
                          widget.icon,
                          widget.close && surface == null && hovered
                              ? Colors.white
                              : bar.buttonIcon,
                          classic: bar.classicGlyphs)),
            ),
          ),
        ),
      ),
    );
    return Semantics(
      button: true,
      label: widget.label,
      onTap: () => unawaited(widget.onPressed()),
      excludeSemantics: true,
      child: Tooltip(message: widget.label, excludeFromSemantics: true, child: button),
    );
  }
}

/// The window buttons' signs, in pixel lines so they stay crisp in any skin.
class _GlyphPainter extends CustomPainter {
  _GlyphPainter(this.glyph, this.color, {this.small = false, this.classic = false});

  /// Boxes and lines instead of signs.
  final bool classic;
  final _Glyph glyph;
  final Color color;

  /// Fine signs inside small round buttons: a cross, a dash and a plus.
  final bool small;

  @override
  void paint(Canvas canvas, Size size) {
    if (classic) {
      final p = Paint()
        ..color = color
        ..strokeWidth = 1
        ..style = PaintingStyle.stroke
        ..isAntiAlias = false;
      final box = (Offset.zero & size).deflate(2.5);
      switch (glyph) {
        case _Glyph.close:
          break;
        case _Glyph.maximize || _Glyph.restore:
          canvas.drawRect(Rect.fromLTWH(box.left, box.top, box.width * 0.55, box.height * 0.55), p);
        case _Glyph.minimize:
          canvas.drawLine(
              Offset(box.left, box.center.dy - 1.5), Offset(box.right, box.center.dy - 1.5), p);
          canvas.drawLine(
              Offset(box.left, box.center.dy + 1.5), Offset(box.right, box.center.dy + 1.5), p);
      }
      return;
    }
    if (small) {
      final p = Paint()
        ..color = color
        ..strokeWidth = math.max(1.1, size.shortestSide / 12)
        ..strokeCap = StrokeCap.round
        ..style = PaintingStyle.stroke;
      final c = size.center(Offset.zero);
      final r = size.shortestSide * 0.21;
      switch (glyph) {
        case _Glyph.close:
          canvas.drawLine(c + Offset(-r, -r), c + Offset(r, r), p);
          canvas.drawLine(c + Offset(r, -r), c + Offset(-r, r), p);
        case _Glyph.minimize:
          canvas.drawLine(c + Offset(-r * 1.2, 0), c + Offset(r * 1.2, 0), p);
        case _Glyph.maximize || _Glyph.restore:
          canvas.drawLine(c + Offset(-r * 1.2, 0), c + Offset(r * 1.2, 0), p);
          canvas.drawLine(c + Offset(0, -r * 1.2), c + Offset(0, r * 1.2), p);
      }
      return;
    }
    final p = Paint()
      ..color = color
      ..strokeWidth = 1.4
      ..style = PaintingStyle.stroke
      ..isAntiAlias = glyph == _Glyph.close;
    final c = size.center(Offset.zero);
    const s = 5.0;
    switch (glyph) {
      case _Glyph.minimize:
        canvas.drawLine(
            c + const Offset(-s, s * 0.6), c + const Offset(s, s * 0.6), p..strokeWidth = 2);
      case _Glyph.maximize:
        canvas.drawRect(Rect.fromCenter(center: c, width: s * 2, height: s * 2), p);
        canvas.drawLine(
            c + const Offset(-s, -s + 1), c + const Offset(s, -s + 1), p..strokeWidth = 2);
      case _Glyph.restore:
        canvas.drawRect(Rect.fromLTWH(c.dx - s, c.dy - s + 3, s * 2 - 3, s * 2 - 3), p);
        canvas.drawPath(
            Path()
              ..moveTo(c.dx - s + 3, c.dy - s + 3)
              ..lineTo(c.dx - s + 3, c.dy - s)
              ..lineTo(c.dx + s, c.dy - s)
              ..lineTo(c.dx + s, c.dy + s - 3)
              ..lineTo(c.dx + s - 3, c.dy + s - 3),
            p);
      case _Glyph.close:
        canvas.drawLine(c + const Offset(-s, -s), c + const Offset(s, s), p..strokeWidth = 1.6);
        canvas.drawLine(c + const Offset(s, -s), c + const Offset(-s, s), p);
    }
  }

  @override
  bool shouldRepaint(_GlyphPainter old) =>
      old.glyph != glyph || old.color != color || old.small != small || old.classic != classic;
}

/// One menu of [SkinMenuBarView]: '&' marks the letter Alt opens it with.
class SkinMenu {
  const SkinMenu(this.label, this.entries, {this.bold = false});
  final String label;
  final List<SkinMenuEntry> entries;

  /// The app's own menu, named in bold.
  final bool bold;
}

class SkinMenuEntry {
  const SkinMenuEntry(this.label, this.onPressed, {this.shortcut, this.checked});
  const SkinMenuEntry.divider()
      : label = '',
        onPressed = null,
        shortcut = null,
        checked = null;
  final String label;
  final VoidCallback? onPressed;
  final SingleActivator? shortcut;
  final bool? checked;
  bool get isDivider => label.isEmpty;
}

/// The text menus under the title bar, drawn by the app in the skin's
/// colours: Alt and a menu's underlined letter open it, arrows move.
class SkinMenuBarView extends StatefulWidget {
  const SkinMenuBarView(
      {super.key,
      required this.bar,
      required this.menus,
      this.clock = false,
      this.embedded = false});
  final SkinMenuBar bar;
  final List<SkinMenu> menus;
  final bool clock;

  /// Drawn inside the title bar, which then is hidden: no surface or
  /// dragging of its own.
  final bool embedded;

  /// Where the menus of a bar drawn above the title bar are, so the title
  /// bar leaves them clickable when it reports the caption.
  static final menusAbove = ValueNotifier<Rect?>(null);

  /// The bar whose menus [menusAbove] holds, so a bar going away clears
  /// only its own and never those of the bar that replaced it.
  static Object? _menusAboveOwner;

  @override
  State<SkinMenuBarView> createState() => _SkinMenuBarViewState();
}

class _SkinMenuBarViewState extends State<SkinMenuBarView> {
  final _first = GlobalKey();
  final _last = GlobalKey();

  @override
  void initState() {
    super.initState();
    _AfterLayout.add(_report);
  }

  @override
  void dispose() {
    _AfterLayout.remove(_report);
    if (SkinMenuBarView._menusAboveOwner == this) {
      SkinMenuBarView._menusAboveOwner = null;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (SkinMenuBarView._menusAboveOwner == null) SkinMenuBarView.menusAbove.value = null;
      });
    }
    super.dispose();
  }

  void _report() {
    if (!mounted || !(widget.bar.top || widget.embedded)) return;
    final first = _first.currentContext?.findRenderObject();
    final last = (_last.currentContext ?? _first.currentContext)?.findRenderObject();
    if (first is! RenderBox || last is! RenderBox || !first.hasSize || !last.hasSize) return;
    final start = first.localToGlobal(Offset.zero);
    final end = last.localToGlobal(last.size.bottomRight(Offset.zero));
    SkinMenuBarView._menusAboveOwner = this;
    SkinMenuBarView.menusAbove.value = Rect.fromPoints(start, end);
  }

  @override
  Widget build(BuildContext context) {
    final bar = widget.bar;
    final colors = context.colors;
    final menuSurface = bar.menu;
    final menuColor = menuSurface?.baseColor ?? colors.surface;
    final menuRadius = menuSurface?.radius ?? 0;
    final highlight = bar.highlight?.baseColor ?? colors.primary;
    final highlightText = bar.highlightText ?? colors.onPrimary;
    final base =
        Theme.of(context).textTheme.labelLarge?.copyWith(fontSize: 13, fontWeight: FontWeight.w400);
    final textStyle = WidgetStatePropertyAll(base);
    final itemText =
        ThemeData.estimateBrightnessForColor(Color.alphaBlend(menuColor, colors.surface)) ==
                Brightness.dark
            ? Colors.white
            : Colors.black;
    bool lit(Set<WidgetState> s) =>
        s.contains(WidgetState.hovered) ||
        s.contains(WidgetState.focused) ||
        s.contains(WidgetState.pressed);
    final itemStyle = ButtonStyle(
      foregroundColor: WidgetStateProperty.resolveWith((s) => s.contains(WidgetState.disabled)
          ? itemText.withValues(alpha: 0.4)
          : lit(s)
              ? highlightText
              : itemText),
      backgroundColor: WidgetStateProperty.resolveWith(
          (s) => !s.contains(WidgetState.disabled) && lit(s) ? highlight : null),
      overlayColor: const WidgetStatePropertyAll(Colors.transparent),
      mouseCursor: const WidgetStatePropertyAll(SystemMouseCursors.basic),
      shape: WidgetStatePropertyAll(
          RoundedRectangleBorder(borderRadius: BorderRadius.circular(menuRadius > 0 ? 4 : 0))),
      minimumSize: const WidgetStatePropertyAll(Size(180, 30)),
      textStyle: textStyle,
    );
    final barStyle = ButtonStyle(
      foregroundColor: WidgetStateProperty.resolveWith((s) => lit(s) ? highlightText : bar.text),
      backgroundColor:
          WidgetStateProperty.resolveWith((s) => lit(s) ? highlight : Colors.transparent),
      overlayColor: const WidgetStatePropertyAll(Colors.transparent),
      mouseCursor: const WidgetStatePropertyAll(SystemMouseCursors.basic),
      shape: const WidgetStatePropertyAll(RoundedRectangleBorder()),
      padding: const WidgetStatePropertyAll(EdgeInsets.symmetric(horizontal: 10)),
      minimumSize: WidgetStatePropertyAll(Size(0, bar.height - 2)),
      textStyle: textStyle,
    );
    final menuStyle = MenuStyle(
      backgroundColor: WidgetStatePropertyAll(menuColor),
      elevation: WidgetStatePropertyAll(menuSurface?.shadows.isNotEmpty ?? false ? 8 : 4),
      shadowColor: WidgetStatePropertyAll(menuSurface?.shadows.firstOrNull?.color ?? Colors.black),
      shape: WidgetStatePropertyAll(RoundedRectangleBorder(
        side: BorderSide(color: menuSurface?.border ?? colors.outline),
        // Menus hang from the bar: square at the top, round below.
        borderRadius: BorderRadius.vertical(bottom: Radius.circular(menuRadius)),
      )),
      padding: WidgetStatePropertyAll(EdgeInsets.symmetric(
          horizontal: menuRadius > 0 ? 4 : 2, vertical: menuRadius > 0 ? 4 : 2)),
    );
    Widget label(String text, {bool bold = false}) {
      final style = bold ? const TextStyle(fontWeight: FontWeight.w700) : null;
      if (bar.underlineKeys) {
        return DefaultTextStyle.merge(style: style, child: MenuAcceleratorLabel(text));
      }
      return Text(text.replaceAll('&', ''), style: style);
    }

    final menus = widget.menus;
    Widget content = SkinBox(
      surface: widget.embedded ? null : bar.surface,
      // The clock and menu highlights repaint apart from the bar's surface.
      child: RepaintBoundary(
          child: SizedBox(
        height: bar.height,
        child: Row(children: [
          Expanded(
              child: MenuBar(
            style: const MenuStyle(
              backgroundColor: WidgetStatePropertyAll(Colors.transparent),
              elevation: WidgetStatePropertyAll(0),
              padding: WidgetStatePropertyAll(EdgeInsets.symmetric(horizontal: 4)),
              shape: WidgetStatePropertyAll(RoundedRectangleBorder()),
            ),
            children: [
              for (final (i, menu) in menus.indexed)
                SubmenuButton(
                  key: i == 0
                      ? _first
                      : i == menus.length - 1
                          ? _last
                          : null,
                  style: barStyle,
                  menuStyle: menuStyle,
                  menuChildren: [
                    for (final entry in menu.entries)
                      if (entry.isDivider)
                        Divider(
                            height: 7,
                            indent: 4,
                            endIndent: 4,
                            color: itemText.withValues(alpha: 0.3))
                      else
                        MenuItemButton(
                          style: itemStyle,
                          onPressed: entry.onPressed,
                          shortcut: entry.shortcut,
                          leadingIcon: entry.checked == null
                              ? const SizedBox(width: 16)
                              : Icon(entry.checked! ? AppIcons.check : null, size: 16),
                          child: label(entry.label),
                        ),
                  ],
                  child: GlassPlate(
                      surface: widget.embedded ? null : bar.surface,
                      child: label(menu.label, bold: menu.bold)),
                ),
            ],
          )),
          if (widget.clock)
            Padding(
                padding: const EdgeInsetsDirectional.only(end: 10),
                child: GlassPlate(surface: bar.surface, child: _Clock(color: bar.text))),
        ]),
      )),
    );
    // Along the top of the window the empty part of the bar moves the
    // window, as the title bar does. Windows does that from the caption.
    if (bar.top && !widget.embedded && !Platform.isWindows && WindowFrame.supported) {
      content = GestureDetector(
        behavior: HitTestBehavior.translucent,
        onPanStart: (_) => unawaited(WindowFrame.startDrag()),
        onDoubleTap: () => unawaited(WindowFrame.toggleMaximize()),
        child: content,
      );
    }
    return content;
  }
}

class _Clock extends StatefulWidget {
  const _Clock({required this.color});
  final Color color;

  @override
  State<_Clock> createState() => _ClockState();
}

class _ClockState extends State<_Clock> {
  late final Timer _timer = Timer.periodic(const Duration(seconds: 15), (_) => setState(() {}));

  @override
  void initState() {
    super.initState();
    _timer;
  }

  @override
  void dispose() {
    _timer.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final now = TimeOfDay.now();
    return Text(
        MaterialLocalizations.of(context).formatTimeOfDay(now,
            alwaysUse24HourFormat: MediaQuery.alwaysUse24HourFormatOf(context)),
        style: TextStyle(
            color: widget.color, fontSize: 13, fontFeatures: const [FontFeature.tabularFigures()]));
  }
}

/// The side rail as a skin draws it: its own surface, and the chosen
/// page on [Skin.navSelected].
class SkinRail extends StatelessWidget {
  const SkinRail(
      {super.key,
      required this.skin,
      required this.destinations,
      required this.selected,
      required this.onSelected,
      this.iconsOnly = false});
  final Skin skin;
  final List<(IconData, IconData, String)> destinations;
  final int? selected;
  final ValueChanged<int> onSelected;

  /// The icons alone, their names as tooltips, in a narrower rail.
  final bool iconsOnly;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final radius = context.controlRadius.topLeft.x;
    return SkinBox(
      surface: skin.sideBar,
      child: SizedBox(
        // Wider on a TV, where the labels are read from across the room.
        width: iconsOnly
            ? (Device.tv ? 72 : 56)
            : Device.tv
                ? 108
                : 84,
        // The rail runs the full height of the window, not just its items.
        height: double.infinity,
        child: SingleChildScrollView(
          padding: const EdgeInsets.symmetric(vertical: Space.m, horizontal: Space.s),
          child: Column(children: [
            for (var i = 0; i < destinations.length; i++) ...[
              _RailItem(
                icon: i == selected ? destinations[i].$2 : destinations[i].$1,
                label: destinations[i].$3,
                selected: i == selected,
                surface: i == selected ? skin.navSelected ?? _wash(colors) : null,
                color: i == selected
                    ? skin.navSelectedText ?? colors.onSurface
                    : skin.navText ?? colors.onSurfaceVariant,
                radius: radius,
                plate: skin.sideBar,
                iconOnly: iconsOnly,
                onTap: () => onSelected(i),
              ),
              const SizedBox(height: Space.xs),
            ],
          ]),
        ),
      ),
    );
  }

  SkinSurface _wash(ColorScheme colors) => SkinSurface.solid(colors.secondaryContainer);
}

class _RailItem extends StatefulWidget {
  const _RailItem(
      {required this.icon,
      required this.label,
      required this.selected,
      required this.surface,
      required this.color,
      required this.radius,
      required this.onTap,
      this.plate,
      this.iconOnly = false});

  final bool iconOnly;

  /// The rail, whose colour the glow behind icon and label takes while
  /// the desktop shows through.
  final SkinSurface? plate;
  final IconData icon;
  final String label;
  final bool selected;
  final SkinSurface? surface;
  final Color color;
  final double radius;
  final VoidCallback onTap;

  @override
  State<_RailItem> createState() => _RailItemState();
}

class _RailItemState extends State<_RailItem> {
  bool _hover = false;
  bool _pressed = false;
  bool _focused = false;

  Widget _plated(Widget child) =>
      widget.surface?.baseColor != null ? child : GlassPlate(surface: widget.plate, child: child);

  @override
  Widget build(BuildContext context) {
    final wash = _pressed
        ? 0.22
        : _hover
            ? 0.12
            : 0.0;
    return Semantics(
      button: true,
      selected: widget.selected,
      label: widget.label,
      child: FocusableActionDetector(
        mouseCursor: SystemMouseCursors.click,
        onShowHoverHighlight: (v) => setState(() => _hover = v),
        onShowFocusHighlight: (v) => setState(() => _focused = v),
        actions: {ActivateIntent: CallbackAction<ActivateIntent>(onInvoke: (_) => widget.onTap())},
        child: GestureDetector(
          onTap: widget.onTap,
          onTapDown: (_) => setState(() => _pressed = true),
          onTapUp: (_) => setState(() => _pressed = false),
          onTapCancel: () => setState(() => _pressed = false),
          // Pressed, the item sinks a little; with the remote's focus it
          // stands out with a ring.
          child: AnimatedScale(
            scale: _pressed
                ? 0.94
                : _focused
                    ? 1.04
                    : 1,
            duration: Motion.of(const Duration(milliseconds: 90)),
            curve: Ease.out,
            child: SkinBox(
              surface:
                  widget.surface?.forState(hovered: _hover, pressed: _pressed, focused: _focused),
              radius: widget.radius,
              child: Container(
                decoration: BoxDecoration(
                  color: wash == 0 || (widget.surface != null && !_pressed)
                      ? null
                      : widget.color.withValues(alpha: wash),
                  borderRadius: BorderRadius.circular(widget.radius),
                  border: _focused ? Border.all(color: widget.color, width: 2.5) : null,
                ),
                padding: const EdgeInsets.symmetric(vertical: Space.s),
                width: double.infinity,
                child: Column(children: [
                  // Words on a chosen item lie on its own solid surface.
                  if (widget.iconOnly)
                    Tooltip(
                        message: widget.label,
                        excludeFromSemantics: true,
                        child: _plated(Icon(widget.icon, color: widget.color, size: 22)))
                  else ...[
                    _plated(Icon(widget.icon, color: widget.color, size: 22)),
                    const SizedBox(height: 2),
                    // Shrunk a little rather than cut, so a long word such as
                    // Subscriptions still reads in the narrow rail.
                    Padding(
                      padding: const EdgeInsets.symmetric(horizontal: 4),
                      child: FittedBox(
                          fit: BoxFit.scaleDown,
                          child: _plated(Text(widget.label,
                              maxLines: 1,
                              style: TextStyle(
                                  fontSize: 12,
                                  color: widget.color,
                                  fontWeight: widget.selected ? FontWeight.w700 : null)))),
                    ),
                  ],
                ]),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// The pages as a row of tabs, along the bottom or under the top bar, in
/// the skin's own look.
class SkinTabBar extends StatelessWidget {
  const SkinTabBar(
      {super.key,
      required this.tabs,
      required this.destinations,
      required this.selected,
      required this.onSelected});
  final SkinTabs tabs;
  final List<(IconData, IconData, String)> destinations;
  final int? selected;
  final ValueChanged<int> onSelected;

  @override
  Widget build(BuildContext context) {
    final radius = context.controlRadius.topLeft.x;
    final items = [
      for (var i = 0; i < destinations.length; i++)
        _TabItem(
          tabs: tabs,
          icon: i == selected ? destinations[i].$2 : destinations[i].$1,
          label: destinations[i].$3,
          selected: i == selected,
          radius: radius,
          onTap: () => onSelected(i),
        ),
    ];
    final bottomInset = tabs.top ? 0.0 : MediaQuery.paddingOf(context).bottom;
    return SkinBox(
      surface: tabs.bar,
      child: Padding(
        padding: EdgeInsets.only(bottom: bottomInset),
        child: SizedBox(
          height: tabs.height,
          width: double.infinity,
          child: tabs.top
              // Words along the top scroll when they don't all fit.
              ? LayoutBuilder(builder: (context, constraints) {
                  // Each word as wide as it needs; shared out evenly when
                  // they all fit, scrolled when they don't.
                  final style = TextStyle(
                      fontSize: tabs.textOnly ? 13 : 11,
                      letterSpacing: tabs.caps ? 0.6 : null,
                      fontWeight: FontWeight.w700);
                  final scaler = MediaQuery.textScalerOf(context);
                  double widthOf(String label) {
                    final painter = TextPainter(
                        text: TextSpan(text: tabs.caps ? label.toUpperCase() : label, style: style),
                        textDirection: Directionality.of(context),
                        textScaler: scaler,
                        maxLines: 1)
                      ..layout();
                    final width = painter.width;
                    painter.dispose();
                    return math.max(72.0, width + 28);
                  }

                  final widths = [for (final d in destinations) widthOf(d.$3)];
                  final total = widths.fold(0.0, (a, b) => a + b);
                  return total <= constraints.maxWidth
                      ? Row(children: [for (final item in items) Expanded(child: item)])
                      : ListView(scrollDirection: Axis.horizontal, children: [
                          for (var i = 0; i < items.length; i++)
                            SizedBox(width: widths[i], child: items[i])
                        ]);
                })
              : Row(children: [for (final item in items) Expanded(child: item)]),
        ),
      ),
    );
  }
}

class _TabItem extends StatefulWidget {
  const _TabItem(
      {required this.tabs,
      required this.icon,
      required this.label,
      required this.selected,
      required this.radius,
      required this.onTap});
  final SkinTabs tabs;
  final IconData icon;
  final String label;
  final bool selected;
  final double radius;
  final VoidCallback onTap;

  @override
  State<_TabItem> createState() => _TabItemState();
}

class _TabItemState extends State<_TabItem> {
  bool _hover = false;
  bool _pressed = false;
  bool _focused = false;

  @override
  Widget build(BuildContext context) {
    final tabs = widget.tabs;
    final color = widget.selected ? tabs.selectedText : tabs.text;
    final wash = _pressed
        ? 0.20
        : _hover
            ? 0.10
            : 0.0;
    final label = Text(
      tabs.caps ? widget.label.toUpperCase() : widget.label,
      maxLines: 1,
      overflow: TextOverflow.ellipsis,
      textAlign: TextAlign.center,
      style: TextStyle(
        fontSize: tabs.textOnly ? 13 : 11,
        color: color,
        letterSpacing: tabs.caps ? 0.6 : null,
        fontWeight: widget.selected ? FontWeight.w700 : FontWeight.w500,
      ),
    );
    // Words on a chosen tab lie on its own solid surface; the others glow
    // on the bar while the desktop shows through.
    Widget plated(Widget child) => widget.selected && tabs.selected?.baseColor != null
        ? child
        : GlassPlate(surface: tabs.bar, child: child);
    final content = tabs.textOnly
        ? Center(child: plated(label))
        : Column(mainAxisAlignment: MainAxisAlignment.center, children: [
            plated(Icon(widget.icon, color: color, size: 24)),
            const SizedBox(height: 2),
            plated(label),
          ]);
    final line = tabs.indicator;
    return Semantics(
      button: true,
      selected: widget.selected,
      label: widget.label,
      child: FocusableActionDetector(
        mouseCursor: SystemMouseCursors.click,
        onShowHoverHighlight: (v) => setState(() => _hover = v),
        onShowFocusHighlight: (v) => setState(() => _focused = v),
        actions: {ActivateIntent: CallbackAction<ActivateIntent>(onInvoke: (_) => widget.onTap())},
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTap: widget.onTap,
          onTapDown: (_) => setState(() => _pressed = true),
          onTapUp: (_) => setState(() => _pressed = false),
          onTapCancel: () => setState(() => _pressed = false),
          child: Stack(children: [
            Positioned.fill(
              child: Padding(
                padding: widget.tabs.selected == null
                    ? EdgeInsets.zero
                    : const EdgeInsets.symmetric(horizontal: 3, vertical: 3),
                child: AnimatedScale(
                  scale: _pressed ? 0.94 : 1,
                  duration: Motion.of(const Duration(milliseconds: 90)),
                  curve: Ease.out,
                  child: SkinBox(
                    surface: widget.selected
                        ? tabs.selected?.forState(hovered: _hover, pressed: _pressed)
                        : null,
                    radius: widget.radius,
                    child: Container(
                      decoration: BoxDecoration(
                        color: wash == 0 || (widget.selected && tabs.selected != null && !_pressed)
                            ? null
                            : tabs.text.withValues(alpha: wash),
                        borderRadius: BorderRadius.circular(widget.radius),
                        border: _focused ? Border.all(color: color, width: 2.5) : null,
                      ),
                      padding: const EdgeInsets.symmetric(horizontal: 4),
                      child: content,
                    ),
                  ),
                ),
              ),
            ),
            if (line != null && widget.selected)
              Positioned(
                left: tabs.top ? 6 : 14,
                right: tabs.top ? 6 : 14,
                top: tabs.top ? null : 0,
                bottom: tabs.top ? 0 : null,
                height: tabs.top ? 4 : 3,
                child: ColoredBox(color: line),
              ),
          ]),
        ),
      ),
    );
  }
}

/// Linux draws no frame round a window without the system title bar, so
/// its edges and corners are made to resize it here.
class ResizeEdges extends StatelessWidget {
  const ResizeEdges({super.key, required this.child});
  final Widget child;

  static const _edge = 5.0;

  @override
  Widget build(BuildContext context) {
    if (!Platform.isLinux) return child;
    return ValueListenableBuilder(
      valueListenable: WindowFrame.maximized,
      builder: (context, maximized, child) => maximized
          ? child!
          : Stack(children: [
              child!,
              _zone(WindowEdge.top, SystemMouseCursors.resizeUp,
                  top: 0, left: _edge, right: _edge, height: _edge),
              _zone(WindowEdge.bottom, SystemMouseCursors.resizeDown,
                  bottom: 0, left: _edge, right: _edge, height: _edge),
              _zone(WindowEdge.left, SystemMouseCursors.resizeLeft,
                  left: 0, top: _edge, bottom: _edge, width: _edge),
              _zone(WindowEdge.right, SystemMouseCursors.resizeRight,
                  right: 0, top: _edge, bottom: _edge, width: _edge),
              _zone(WindowEdge.topLeft, SystemMouseCursors.resizeUpLeft,
                  top: 0, left: 0, width: _edge * 2, height: _edge * 2),
              _zone(WindowEdge.topRight, SystemMouseCursors.resizeUpRight,
                  top: 0, right: 0, width: _edge * 2, height: _edge * 2),
              _zone(WindowEdge.bottomLeft, SystemMouseCursors.resizeDownLeft,
                  bottom: 0, left: 0, width: _edge * 2, height: _edge * 2),
              _zone(WindowEdge.bottomRight, SystemMouseCursors.resizeDownRight,
                  bottom: 0, right: 0, width: _edge * 2, height: _edge * 2),
            ]),
      child: child,
    );
  }

  Widget _zone(WindowEdge edge, MouseCursor cursor,
          {double? top,
          double? bottom,
          double? left,
          double? right,
          double? width,
          double? height}) =>
      Positioned(
        top: top,
        bottom: bottom,
        left: left,
        right: right,
        width: width,
        height: height,
        child: MouseRegion(
          cursor: cursor,
          child: GestureDetector(
              behavior: HitTestBehavior.opaque,
              onPanStart: (_) => unawaited(WindowFrame.startResize(edge))),
        ),
      );
}

/// Whether [skin]'s own title bar is in use.
/// Whether macOS's own red, amber and green buttons stand in [bar] in place
/// of the skin's: everywhere but in skins that copy a Windows desktop.
bool systemButtonsIn(SkinTitleBar bar) => Platform.isMacOS && !bar.ownButtonsOnMac;

/// Where macOS's buttons sit in a skin's title bar: centred in its height,
/// as far from the left edge as from the top and bottom (within the
/// system's usual 7 to 14 points), on a dark or light ground. [room] is
/// what the bar leaves free for them at its start.
typedef MacButtons = ({double height, double left, double room, bool dark});

MacButtons macButtonsIn(SkinTitleBar bar) {
  // The system's buttons are 14 points across, 20 apart, and need a bar
  // of at least 28 points.
  final height = math.max(bar.height, 28.0);
  final left = ((height - 14) / 2).clamp(7.0, 14.0);
  return (
    height: height,
    left: left,
    room: left + 54 + left,
    dark: bar.text.computeLuminance() > 0.4,
  );
}

/// The title bar and menu bar the legacy look (no skin) draws once its
/// system title bar is hidden: plain, in [theme]'s own colours. Made again
/// only when those colours change.
Skin legacyBars(ThemeData theme) {
  final colors = theme.colorScheme;
  final key = (
    theme.brightness,
    colors.surface,
    colors.onSurface,
    colors.primary,
    colors.outlineVariant,
    colors.surfaceContainer
  );
  if (_legacyBars case (final known, final skin) when known == key) return skin;
  String hex(Color c) => '#${(c.toARGB32() & 0xFFFFFF).toRadixString(16).padLeft(6, '0')}';
  final skin = Skin.parse({
    'lumtubSkin': 1,
    'id': 'legacy',
    'brightness': theme.brightness == Brightness.dark ? 'dark' : 'light',
    'colors': {
      'page': hex(colors.surface),
      'text': hex(colors.onSurface),
      'accent': hex(colors.primary),
      'card': hex(colors.surfaceContainer),
      'border': hex(colors.outlineVariant),
    },
    'window': {
      'titleBar': {
        'height': 32,
        'surface': {
          'fill': [hex(colors.surfaceContainer)]
        },
      },
      'menuBar': {'height': 32},
    },
  }, folder: '', builtIn: true);
  _legacyBars = (key, skin);
  return skin;
}

(Object, Skin)? _legacyBars;

bool usesSkinTitleBar(Skin? skin, {required bool systemTitleBar}) =>
    skin?.titleBar != null && !systemTitleBar && WindowFrame.supported;

/// Whether [skin] draws its menu bar in the window. On macOS the menus are
/// in the system's menu bar; only skins that copy a Windows desktop draw
/// theirs in the window too.
bool drawsMenuBar(Skin? skin, {required bool systemTitleBar}) =>
    skin?.menuBar != null &&
    WindowFrame.supported &&
    !systemTitleBar &&
    (!Platform.isMacOS || (skin?.titleBar?.ownButtonsOnMac ?? false));

/// Keyboard shortcuts of the menus also work while the menus are closed.
Map<ShortcutActivator, VoidCallback> menuShortcuts(List<SkinMenu> menus) => {
      for (final menu in menus)
        for (final entry in menu.entries)
          if (entry.shortcut != null && entry.onPressed != null) entry.shortcut!: entry.onPressed!,
    };
