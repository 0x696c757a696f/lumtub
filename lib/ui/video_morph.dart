import 'package:flutter/rendering.dart';
import 'package:material_ui/material_ui.dart';

import 'common.dart';
import 'motion.dart';

/// Where the video was last shown on screen, so the next place it shows in
/// can grow out of that one: a card's picture into the watch page's
/// player, the player into the mini player in the corner, and the mini
/// player back into the page.
abstract final class VideoStage {
  /// The watch page's player while that page is on screen, in window
  /// coordinates.
  static Rect? watch;

  /// The mini player's picture while it shows.
  static Rect? mini;

  static Rect? _launch;
  static DateTime _launchAt = DateTime(0);

  /// A place left this long ago is no longer where the video comes from.
  static const _fresh = Duration(milliseconds: 600);

  /// Notes [rect], in window coordinates, as the place a video is opened
  /// from, such as the card that was pressed.
  static void launchFrom(Rect rect) {
    _launch = rect;
    _launchAt = DateTime.now();
  }

  /// Notes the picture of the card or row at [card], the first 16:9 box
  /// under it, as the place the video is opened from.
  static void launchFromCard(BuildContext card) {
    if (!card.mounted) return;
    RenderBox? picture;
    void visit(Element e) {
      if (picture != null) return;
      final widget = e.widget;
      if (widget is AspectRatio && (widget.aspectRatio - 16 / 9).abs() < 0.01) {
        final box = e.renderObject;
        if (box is RenderBox && box.attached && box.hasSize) picture = box;
        return;
      }
      e.visitChildElements(visit);
    }

    card.visitChildElements(visit);
    final box = picture ?? card.findRenderObject();
    if (box is! RenderBox || !box.attached || !box.hasSize) return;
    launchFrom(box.localToGlobal(Offset.zero) & box.size);
  }

  /// The place noted by [launchFrom] just now, once.
  static Rect? takeLaunch() {
    final rect = _launch;
    _launch = null;
    if (rect == null || DateTime.now().difference(_launchAt) > _fresh) return null;
    return rect;
  }

  /// How long the video takes to move from one place to the next: a full
  /// screen expansion's 450 ms on a phone, two thirds of that with a mouse.
  static Duration get duration => Motion.of(Duration(milliseconds: touchFirst ? 450 : 320));
}

/// Tells [onRect] where its child is drawn in the window, at each paint,
/// and null once it is gone.
class StageRecorder extends SingleChildRenderObjectWidget {
  const StageRecorder({super.key, required this.onRect, super.child});
  final void Function(Rect? rect) onRect;

  @override
  RenderObject createRenderObject(BuildContext context) => _RenderStageRecorder(onRect);

  @override
  void updateRenderObject(BuildContext context, RenderObject renderObject) =>
      (renderObject as _RenderStageRecorder).onRect = onRect;
}

class _RenderStageRecorder extends RenderProxyBox {
  _RenderStageRecorder(this.onRect);
  void Function(Rect? rect) onRect;

  @override
  void paint(PaintingContext context, Offset offset) {
    super.paint(context, offset);
    if (hasSize) onRect(localToGlobal(Offset.zero) & size);
  }

  @override
  void detach() {
    onRect(null);
    super.detach();
  }
}

/// The watch page's player growing out of the place the video was opened
/// from ([VideoStage.takeLaunch]): it starts over that place, at its size,
/// and moves and grows into its own. Without such a place, or with
/// animations reduced, it is simply there.
class GrowFrom extends StatefulWidget {
  const GrowFrom({super.key, required this.child});
  final Widget child;

  @override
  State<GrowFrom> createState() => _GrowFromState();
}

class _GrowFromState extends State<GrowFrom> with SingleTickerProviderStateMixin {
  late final AnimationController _controller = AnimationController(vsync: this, value: 1);
  late final CurvedAnimation _curve = CurvedAnimation(parent: _controller, curve: Ease.curve);
  Rect? _from;
  bool _hidden = false;

  @override
  void initState() {
    super.initState();
    final from = Motion.reduced ? null : VideoStage.takeLaunch();
    if (from == null) return;
    _hidden = true;
    WidgetsBinding.instance.addPostFrameCallback((_) => _start(from));
  }

  void _start(Rect from) {
    if (!mounted) return;
    final box = context.findRenderObject();
    if (box is! RenderBox || !box.attached || !box.hasSize || box.size.isEmpty) {
      setState(() => _hidden = false);
      return;
    }
    final origin = box.localToGlobal(Offset.zero);
    setState(() {
      _hidden = false;
      _from = from.shift(-origin);
    });
    _controller
      ..duration = VideoStage.duration
      ..forward(from: 0);
  }

  @override
  void dispose() {
    _curve.dispose();
    _controller.dispose();
    super.dispose();
  }

  /// The same widgets at rest as on the way, so the player in [child] is
  /// never built again.
  @override
  Widget build(BuildContext context) => Opacity(
        opacity: _hidden ? 0 : 1,
        child: LayoutBuilder(
          builder: (context, constraints) => AnimatedBuilder(
            animation: _curve,
            child: widget.child,
            builder: (context, child) =>
                Transform(transform: _matrix(constraints.biggest), child: child),
          ),
        ),
      );

  Matrix4 _matrix(Size size) {
    final from = _from;
    final t = _curve.value;
    if (from == null || t >= 1 || !size.isFinite || size.isEmpty) return Matrix4.identity();
    final sx = from.width / size.width;
    final sy = from.height / size.height;
    return Matrix4.identity()
      ..translateByDouble(from.left * (1 - t), from.top * (1 - t), 0, 1)
      ..scaleByDouble(sx + (1 - sx) * t, sy + (1 - sy) * t, 1, 1);
  }
}
