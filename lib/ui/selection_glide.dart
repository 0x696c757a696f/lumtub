import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import 'motion.dart';

/// Where the chosen one's mark lies, in the coordinates of the
/// [SelectionGlide] measuring it, or null when nothing is chosen.
typedef MarkFinder = Rect? Function(BuildContext glide, RenderBox box);

/// One mark for the chosen item of a row or column of choices, such as the
/// pill behind a navigation rail's page: when the choice changes, the mark
/// travels from the old item to the new one instead of one fading out and
/// the other in. Its leading edge goes first and the trailing edge follows,
/// so it stretches on the way and draws together on arrival, a little
/// thinner while stretched.
///
/// The mark is painted under [child], which leaves its own mark out. A
/// change of layout (a resized window, a longer label) moves the mark at
/// once; only a new [selected] makes it travel. A new choice during the
/// journey turns it from where it is. With animations reduced it moves at
/// once.
class SelectionGlide extends StatefulWidget {
  const SelectionGlide({
    super.key,
    required this.selected,
    required this.find,
    required this.decoration,
    required this.child,
    this.mark,
    this.shells,
    this.shell,
  });

  /// Which item is chosen; a new value makes the mark travel.
  final Object? selected;
  final MarkFinder find;

  /// The mark itself, painted into the rect [find] gives.
  final Decoration? decoration;

  /// Told where the mark is on each frame, for labels whose colour follows
  /// it.
  final ValueNotifier<Rect?>? mark;

  /// The items' own backgrounds, painted under the mark with [shell] when
  /// the items leave theirs out, so the mark passes over them.
  final List<Rect> Function(BuildContext glide, RenderBox box)? shells;
  final Decoration? shell;
  final Widget child;

  /// How long the journey takes: the selection pill's 400 ms on a phone,
  /// two thirds of it with a mouse.
  static Duration duration(BuildContext context) => Duration(
          milliseconds: switch (Theme.of(context).platform) {
        TargetPlatform.android || TargetPlatform.iOS => 420,
        _ => 300,
      });

  /// [from] on its way to [to] at [t]: the edge facing the journey leads,
  /// and the mark is thinner across the way it goes while stretched.
  @visibleForTesting
  static Rect between(Rect from, Rect to, double t) {
    if (t <= 0) return from;
    if (t >= 1) return to;
    final lead = Ease.curve.transform(math.min(1, t / 0.75));
    final trail = Ease.curve.transform(math.max(0, (t - 0.2) / 0.8));
    double edge(double a, double b, bool leads) => a + (b - a) * (leads ? lead : trail);
    final dx = to.center.dx - from.center.dx;
    final dy = to.center.dy - from.center.dy;
    var r = Rect.fromLTRB(
      edge(from.left, to.left, dx < 0),
      edge(from.top, to.top, dy < 0),
      edge(from.right, to.right, dx > 0),
      edge(from.bottom, to.bottom, dy > 0),
    );
    final across = dx.abs() >= dy.abs();
    final rest = across ? math.max(from.width, to.width) : math.max(from.height, to.height);
    final now = across ? r.width : r.height;
    final stretch = rest <= 0 ? 0.0 : ((now - rest) / rest).clamp(0.0, 1.0);
    final thin = 1 - 0.15 * stretch;
    if (thin < 1) {
      r = across
          ? Rect.fromCenter(center: r.center, width: r.width, height: r.height * thin)
          : Rect.fromCenter(center: r.center, width: r.width * thin, height: r.height);
    }
    return r;
  }

  /// Where the mark of the glide at [element] is drawn now, in its
  /// coordinates.
  @visibleForTesting
  static Rect? debugMarkOf(Element element) =>
      ((element as StatefulElement).state as _SelectionGlideState)._current;

  @override
  State<SelectionGlide> createState() => _SelectionGlideState();
}

class _SelectionGlideState extends State<SelectionGlide> with SingleTickerProviderStateMixin {
  late final AnimationController _controller = AnimationController(vsync: this)
    ..addListener(_moved);
  final _repaint = ValueNotifier<int>(0);
  Rect? _from;
  Rect? _to;
  Object? _measuredFor;
  bool _measuring = false;
  List<Rect> _shells = const [];

  Rect? get _current {
    final from = _from;
    final to = _to;
    if (to == null) return null;
    if (from == null || !_controller.isAnimating) return to;
    return SelectionGlide.between(from, to, _controller.value);
  }

  void _moved() {
    _repaint.value++;
    widget.mark?.value = _current;
  }

  @override
  void didUpdateWidget(SelectionGlide old) {
    super.didUpdateWidget(old);
    if (old.mark != widget.mark) widget.mark?.value = _current;
  }

  void _measure() {
    _measuring = false;
    if (!mounted) return;
    final box = context.findRenderObject();
    if (box is! RenderBox || !box.hasSize || !box.attached) return;
    final found = widget.find(context, box);
    final shells = widget.shells?.call(context, box) ?? const <Rect>[];
    if (!listEquals(shells, _shells)) {
      _shells = shells;
      _repaint.value++;
    }
    final chosen = widget.selected;
    final travels = chosen != _measuredFor && _to != null && found != null;
    _measuredFor = chosen;
    if (found == _to && !travels) return;
    final duration = SelectionGlide.duration(context);
    if (travels && !Motion.reduced && Motion.of(duration) > Duration.zero) {
      _from = _current;
      _to = found;
      _controller
        ..duration = duration
        ..forward(from: 0);
    } else if (_controller.isAnimating && !travels && found != null) {
      // The layout changed during the journey: it ends where the item now is.
      _to = found;
    } else {
      _controller.stop();
      _from = null;
      _to = found;
    }
    _moved();
  }

  @override
  void dispose() {
    _controller.dispose();
    _repaint.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    // Measured after every layout this widget takes part in; the items'
    // places are only known then.
    if (!_measuring) {
      _measuring = true;
      WidgetsBinding.instance.addPostFrameCallback((_) => _measure());
    }
    final decoration = widget.decoration;
    return NotificationListener<SizeChangedLayoutNotification>(
      onNotification: (_) {
        if (!_measuring) {
          _measuring = true;
          WidgetsBinding.instance.addPostFrameCallback((_) => _measure());
        }
        return false;
      },
      child: CustomPaint(
        painter: decoration == null
            ? null
            : _MarkPainter(decoration, () => _current, Directionality.of(context), _repaint,
                shell: widget.shell, shells: () => _shells),
        child: SizeChangedLayoutNotifier(child: widget.child),
      ),
    );
  }
}

class _MarkPainter extends CustomPainter {
  _MarkPainter(this.decoration, this.rect, this.direction, Listenable repaint,
      {required this.shells, this.shell})
      : super(repaint: repaint);
  final Decoration decoration;
  final Rect? Function() rect;
  final TextDirection direction;
  final Decoration? shell;
  final List<Rect> Function() shells;

  void _paint(Canvas canvas, Decoration decoration, Rect r) {
    final painter = decoration.createBoxPainter(_ignore);
    painter.paint(canvas, r.topLeft, ImageConfiguration(size: r.size, textDirection: direction));
    painter.dispose();
  }

  @override
  void paint(Canvas canvas, Size size) {
    if (shell case final shell?) {
      for (final r in shells()) {
        _paint(canvas, shell, r);
      }
    }
    final r = rect();
    if (r == null || r.isEmpty) return;
    _paint(canvas, decoration, r);
  }

  @override
  bool shouldRepaint(_MarkPainter old) => old.decoration != decoration || old.shell != shell;
}

/// The rect of the first [Material] under [item], such as a chip's body
/// without the room around it that only widens where it can be tapped, in
/// [box]'s coordinates.
Rect? materialRectIn(BuildContext? item, RenderBox box) {
  if (item == null || !item.mounted) return null;
  Rect? found;
  void visit(Element e) {
    if (found != null) return;
    if (e.widget is Material) {
      final body = e.renderObject;
      if (body is RenderBox && body.hasSize && body.attached) {
        found = body.localToGlobal(Offset.zero, ancestor: box) & body.size;
      }
      return;
    }
    e.visitChildElements(visit);
  }

  item.visitChildElements(visit);
  return found;
}

/// How much of [item] the travelling [mark] covers across its width: 0 to 1,
/// for a label turning to its chosen colour as the mark arrives.
double markCover(Rect? mark, Rect? item) {
  if (mark == null || item == null || item.width <= 0) return 0;
  final overlap = math.min(mark.right, item.right) - math.max(mark.left, item.left);
  return (overlap / item.width).clamp(0.0, 1.0);
}

/// The rect of the [index]th [NavigationIndicator] under [glide], in order
/// of the destinations, for a [NavigationRail] or [NavigationBar]: their
/// own indicators are made clear and [SelectionGlide] paints the one mark.
Rect? navigationIndicatorRect(BuildContext glide, RenderBox box, int? index) {
  if (index == null || index < 0) return null;
  var seen = 0;
  Rect? found;
  void visit(Element e) {
    if (found != null) return;
    if (e.widget is NavigationIndicator) {
      if (seen++ == index) {
        final indicator = e.renderObject;
        if (indicator is RenderBox && indicator.hasSize && indicator.attached) {
          found = indicator.localToGlobal(Offset.zero, ancestor: box) & indicator.size;
        }
      }
      return;
    }
    e.visitChildElements(visit);
  }

  glide.visitChildElements(visit);
  return found;
}

/// A [NavigationRail] or [NavigationBar] whose selection pill travels from
/// page to page. Its own background and indicators are made clear: the
/// background is painted here, under the one travelling pill.
class GlidingNavigation extends StatelessWidget {
  const GlidingNavigation({
    super.key,
    required this.selectedIndex,
    required this.background,
    required this.child,
  });

  final int? selectedIndex;
  final Color? background;

  /// The rail or bar, with a clear background of its own.
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final rail = NavigationRailTheme.of(context);
    final bar = NavigationBarTheme.of(context);
    final rest = theme.colorScheme.secondaryContainer;
    final railMark = ShapeDecoration(
        color: rail.indicatorColor ?? rest, shape: rail.indicatorShape ?? const StadiumBorder());
    final barMark = ShapeDecoration(
        color: bar.indicatorColor ?? rest, shape: bar.indicatorShape ?? const StadiumBorder());
    final isRail = child is NavigationRail;
    return Material(
      color: background ?? Colors.transparent,
      child: SelectionGlide(
        selected: selectedIndex,
        find: (glide, box) => navigationIndicatorRect(glide, box, selectedIndex),
        decoration: isRail ? railMark : barMark,
        child: Theme(
          data: theme.copyWith(
            navigationRailTheme: rail.copyWith(indicatorColor: Colors.transparent),
            navigationBarTheme: bar.copyWith(indicatorColor: Colors.transparent),
          ),
          child: child,
        ),
      ),
    );
  }
}

void _ignore() {}
