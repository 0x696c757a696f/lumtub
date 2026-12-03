import 'package:flutter/scheduler.dart';
import 'package:flutter/widgets.dart';

import 'motion.dart';

/// The items of one list or grid that move to their new places when the
/// list changes, instead of jumping there: a video removed lets the ones
/// after it slide up, and switching between grid and rows carries each
/// card from where it was to where it now is. Items new to the screen fade
/// in as the others arrive. Scrolling or resizing the window moves nothing
/// by itself: only [arm] before a change does.
class ReflowGroup {
  final _items = <Object, _ReflowItemState>{};
  Map<Object, Offset> _before = const {};
  bool _hadItems = false;
  Duration? _armedAt;

  /// Notes where every item is now, as the list is about to change.
  void arm() {
    if (Motion.reduced) return;
    final before = <Object, Offset>{};
    for (final MapEntry(:key, :value) in _items.entries) {
      final at = value._place();
      if (at != null) before[key] = at;
    }
    _before = before;
    _hadItems = before.isNotEmpty;
    _armedAt = SchedulerBinding.instance.currentSystemFrameTimeStamp;
  }

  /// Where the item [id] was before the change, once, and whether a change
  /// is under way at all.
  (bool, Offset?) _take(Object id) {
    final at = _armedAt;
    final now = SchedulerBinding.instance.currentSystemFrameTimeStamp;
    // Only the frames right after the change.
    if (at == null || now - at > const Duration(milliseconds: 250)) return (false, null);
    return (_hadItems, _before.remove(id));
  }
}

/// Provides a [ReflowGroup] to the [ReflowItem]s below, a sliver or a box.
class ReflowScope extends InheritedWidget {
  const ReflowScope({super.key, required this.group, required super.child});
  final ReflowGroup group;

  static ReflowGroup? of(BuildContext context) =>
      context.getInheritedWidgetOfExactType<ReflowScope>()?.group;

  @override
  bool updateShouldNotify(ReflowScope oldWidget) => oldWidget.group != group;
}

/// One item of a [ReflowScope]'s list, known by [id] across the change.
class ReflowItem extends StatefulWidget {
  const ReflowItem({super.key, required this.id, required this.child});
  final Object id;
  final Widget child;

  @override
  State<ReflowItem> createState() => _ReflowItemState();
}

class _ReflowItemState extends State<ReflowItem> with SingleTickerProviderStateMixin {
  ReflowGroup? _group;
  Object? _registered;
  AnimationController? _controller;
  Offset _from = Offset.zero;
  bool _fadesIn = false;

  /// Where this item is in its scrolling view, as the person sees it.
  Offset? _place() {
    final box = context.findRenderObject();
    if (box is! RenderBox || !box.attached || !box.hasSize) return null;
    final view = Scrollable.maybeOf(context)?.context.findRenderObject();
    return box.localToGlobal(Offset.zero, ancestor: view is RenderBox ? view : null);
  }

  void _register() {
    final group = ReflowScope.of(context);
    if (group == _group && _registered == widget.id) return;
    _unregister();
    _group = group;
    _registered = widget.id;
    // An item built again in another slot takes over its id from the old
    // one, which leaves only itself when it goes.
    group?._items[widget.id] = this;
  }

  void _unregister() {
    final group = _group;
    if (group != null && identical(group._items[_registered], this)) {
      group._items.remove(_registered);
    }
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _register();
    _settleLater();
  }

  @override
  void didUpdateWidget(ReflowItem old) {
    super.didUpdateWidget(old);
    _register();
    _settleLater();
  }

  void _settleLater() {
    if (_group == null) return;
    SchedulerBinding.instance.addPostFrameCallback((_) => _settle());
  }

  /// After the change's layout: from the old place to the new one.
  void _settle() {
    final group = _group;
    if (!mounted || group == null) return;
    final (changing, before) = group._take(widget.id);
    if (!changing) return;
    final now = _place();
    final controller =
        _controller ??= AnimationController(vsync: this)..addListener(() => setState(() {}));
    if (before == null) {
      // New to the screen: it fades in once the others are half way.
      if (now == null) return;
      _from = Offset.zero;
      _fadesIn = true;
    } else {
      if (now == null) return;
      final delta = before - now;
      if (delta.distanceSquared < 0.25) return;
      // Turning from where it was shown in the middle of a journey.
      final t = controller.isAnimating ? 1 - _curve(controller.value) : 0.0;
      _from = delta + _from * t;
      _fadesIn = false;
    }
    controller
      ..duration = Motion.of(Ease.move)
      ..forward(from: 0);
  }

  static double _curve(double t) => Curves.easeInOutCubic.transform(t);

  @override
  void dispose() {
    _unregister();
    _controller?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    // The same widgets at rest as on the way, so the item keeps its state.
    final controller = _controller;
    final moving = controller != null && controller.isAnimating;
    final t = moving ? controller.value : 1.0;
    return Opacity(
      opacity:
          moving && _fadesIn ? Curves.easeOut.transform(((t - 0.45) / 0.55).clamp(0.0, 1.0)) : 1,
      child: Transform.translate(
          offset: moving && !_fadesIn ? _from * (1 - _curve(t)) : Offset.zero, child: widget.child),
    );
  }
}

/// A list or grid, a sliver or a box, whose [ReflowItem]s move to their new
/// places when [change] differs from the last build's, such as when an item
/// leaves or the layout switches between grid and rows.
class ReflowArea extends StatefulWidget {
  const ReflowArea({super.key, required this.change, required this.child});

  /// Anything that names the list's order and look; compared with ==.
  final Object change;
  final Widget child;

  /// A [change] for a list of [ids] shown as [look].
  static Object of(Iterable<Object> ids, Object? look) => (look, Object.hashAll(ids));

  @override
  State<ReflowArea> createState() => _ReflowAreaState();
}

class _ReflowAreaState extends State<ReflowArea> {
  final _group = ReflowGroup();

  @override
  void didUpdateWidget(ReflowArea old) {
    super.didUpdateWidget(old);
    // The items are still laid out where the last frame showed them.
    if (old.change != widget.change) _group.arm();
  }

  @override
  Widget build(BuildContext context) => ReflowScope(group: _group, child: widget.child);
}
