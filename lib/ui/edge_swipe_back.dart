import 'package:material_ui/material_ui.dart';

import '../app_log.dart';
import 'app_icons.dart';
import 'motion.dart';

/// iOS's swipe from the left edge back to the page before. Pages in Lumtub
/// are not routes of their own, so the system's swipe does not reach them.
/// In a right-to-left language the swipe starts at the right edge.
///
/// The page follows the finger. Where [follows] says no (a video shows,
/// which is a native view on iOS) the page stays put and
/// a back arrow comes in from the edge instead: a native view moved off the
/// screen and back left the whole window blank on iPhones. Letting go far
/// or fast enough goes back at once, with the page already back in place,
/// so the window never waits on an animation to show the page again.
class EdgeSwipeBack extends StatefulWidget {
  const EdgeSwipeBack(
      {super.key,
      required this.enabled,
      required this.canGoBack,
      required this.onBack,
      required this.child,
      this.follows});
  final bool enabled;
  final bool Function() canGoBack;
  final VoidCallback onBack;
  final Widget child;

  /// Asked as a swipe starts: whether the page follows the finger. Null:
  /// always.
  final bool Function()? follows;

  /// How far in from the edge a swipe may start.
  static const edge = 20.0;

  /// The back arrow's size, where the page stays put.
  static const arrow = 44.0;

  @override
  State<EdgeSwipeBack> createState() => _EdgeSwipeBackState();
}

class _EdgeSwipeBackState extends State<EdgeSwipeBack> with SingleTickerProviderStateMixin {
  late final _offset =
      AnimationController(vsync: this, lowerBound: 0, upperBound: double.infinity, value: 0);
  bool _dragging = false;
  bool _follows = true;
  double _arrowY = 0;

  @override
  void dispose() {
    _offset.dispose();
    super.dispose();
  }

  void _start(DragStartDetails details) {
    _dragging = widget.canGoBack();
    if (!_dragging) return;
    _offset
      ..stop()
      ..value = 0;
    setState(() {
      _follows = widget.follows?.call() ?? true;
      _arrowY = details.localPosition.dy;
    });
  }

  void _update(DragUpdateDetails details, bool rtl) {
    if (!_dragging) return;
    final delta = details.primaryDelta ?? 0;
    _offset.value = (_offset.value + (rtl ? -delta : delta)).clamp(0, double.infinity);
  }

  void _end(DragEndDetails details, double width, bool rtl) {
    if (!_dragging) return;
    _dragging = false;
    final velocity = (details.primaryVelocity ?? 0) * (rtl ? -1 : 1);
    final far = _offset.value;
    if (far > width / 3 || velocity > 700) {
      // Back in place first, in the same frame as the page before.
      _offset.value = 0;
      logInfo('Edge swipe back (${far.round()} of ${width.round()} px, '
          '${velocity.round()} px/s, ${_follows ? 'page followed' : 'arrow'})');
      widget.onBack();
    } else {
      _settle();
    }
  }

  void _cancel() {
    if (!_dragging) return;
    _dragging = false;
    _settle();
  }

  void _settle() {
    final duration = Motion.of(const Duration(milliseconds: 220));
    if (duration == Duration.zero) {
      _offset.value = 0;
    } else {
      _offset.animateTo(0, duration: duration, curve: Curves.easeOut).ignore();
    }
  }

  @override
  Widget build(BuildContext context) {
    if (!widget.enabled) return widget.child;
    final rtl = Directionality.of(context) == TextDirection.rtl;
    return LayoutBuilder(builder: (context, constraints) {
      final width = constraints.maxWidth;
      return Stack(children: [
        // The same widgets either way, so the page under them is kept.
        AnimatedBuilder(
          animation: _offset,
          builder: (context, child) {
            final moved = _follows ? _offset.value : 0.0;
            return Transform.translate(offset: Offset(rtl ? -moved : moved, 0), child: child);
          },
          child: widget.child,
        ),
        if (!_follows)
          AnimatedBuilder(
            animation: _offset,
            builder: (context, _) {
              final progress = (_offset.value / (width / 3)).clamp(0.0, 1.0);
              if (progress == 0) return const SizedBox.shrink();
              return PositionedDirectional(
                start: progress * 24 - EdgeSwipeBack.arrow / 2,
                top: _arrowY - EdgeSwipeBack.arrow / 2,
                child: IgnorePointer(
                  child: Opacity(
                    opacity: progress,
                    child: _BackArrow(ready: progress >= 1),
                  ),
                ),
              );
            },
          ),
        PositionedDirectional(
          start: 0,
          top: 0,
          bottom: 0,
          width: EdgeSwipeBack.edge,
          child: GestureDetector(
            behavior: HitTestBehavior.translucent,
            onHorizontalDragStart: _start,
            onHorizontalDragUpdate: (details) => _update(details, rtl),
            onHorizontalDragEnd: (details) => _end(details, width, rtl),
            onHorizontalDragCancel: _cancel,
          ),
        ),
      ]);
    });
  }
}

/// The round back arrow shown while swiping where the page stays put;
/// filled once letting go would go back.
class _BackArrow extends StatelessWidget {
  const _BackArrow({required this.ready});
  final bool ready;

  @override
  Widget build(BuildContext context) {
    final colors = Theme.of(context).colorScheme;
    return SizedBox.square(
      dimension: EdgeSwipeBack.arrow,
      child: DecoratedBox(
        decoration: BoxDecoration(
          shape: BoxShape.circle,
          color: ready ? colors.primary : colors.surfaceContainerHighest,
          boxShadow: const [BoxShadow(color: Color(0x40000000), blurRadius: 8)],
        ),
        child:
            Icon(AppIcons.arrowLeft, size: 22, color: ready ? colors.onPrimary : colors.onSurface),
      ),
    );
  }
}
