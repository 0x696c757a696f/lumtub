import 'package:flutter/gestures.dart';
import 'package:material_ui/material_ui.dart';

import 'common.dart';
import 'motion.dart';

/// Where the pointer last went down, so a dialog it opened can grow out of
/// that place instead of appearing in the middle of the window.
abstract final class TapOrigin {
  static Offset? _at;
  static DateTime _when = DateTime(0);
  static bool _watching = false;

  /// A dialog opening this long after the press was opened by something
  /// else, such as a key or a timer, and grows from the middle.
  static const _fresh = Duration(milliseconds: 800);

  /// Starts noting presses anywhere in the window.
  static void watch() {
    if (_watching) return;
    _watching = true;
    GestureBinding.instance.pointerRouter.addGlobalRoute((event) {
      if (event is PointerDownEvent) {
        _at = event.position;
        _when = DateTime.now();
      }
    });
  }

  /// The place of a press just now, or null.
  static Offset? get recent =>
      _at != null && DateTime.now().difference(_when) < _fresh ? _at : null;
}

/// How long a dialog takes to open: the article's 350 to 500 ms for a panel
/// on a phone, two thirds of that with a mouse; it closes faster.
AnimationStyle dialogAnimation() => AnimationStyle(
      duration: Motion.fade(Duration(milliseconds: touchFirst ? 340 : 230)),
      reverseDuration: Motion.fade(const Duration(milliseconds: 150)),
      curve: Ease.out,
      reverseCurve: Curves.easeIn,
    );

/// [showDialog] whose dialog grows out of the place just pressed, such as
/// the button that opened it, while it fades in; closing, it draws back
/// there. With animations reduced it only fades.
Future<T?> showAppDialog<T>({
  required BuildContext context,
  required WidgetBuilder builder,
  bool barrierDismissible = true,
  Color? barrierColor,
  String? barrierLabel,
  bool useSafeArea = true,
  bool useRootNavigator = true,
  RouteSettings? routeSettings,
  Offset? anchorPoint,
  TraversalEdgeBehavior? traversalEdgeBehavior,
  bool fullscreenDialog = false,
  bool? requestFocus,
}) {
  final origin = TapOrigin.recent;
  return showDialog<T>(
    context: context,
    builder: (context) => DialogGrowth(origin: origin, child: builder(context)),
    barrierDismissible: barrierDismissible,
    barrierColor: barrierColor,
    barrierLabel: barrierLabel,
    useSafeArea: useSafeArea,
    useRootNavigator: useRootNavigator,
    routeSettings: routeSettings,
    anchorPoint: anchorPoint,
    traversalEdgeBehavior: traversalEdgeBehavior,
    fullscreenDialog: fullscreenDialog,
    requestFocus: requestFocus,
    animationStyle: dialogAnimation(),
  );
}

/// A dialog growing from [origin], a place in the window, with its route's
/// animation; from a hair smaller in place when there is no origin.
class DialogGrowth extends StatefulWidget {
  const DialogGrowth({super.key, required this.origin, required this.child});
  final Offset? origin;
  final Widget child;

  /// How small the dialog starts, from the place pressed and without one.
  static const fromPress = 0.8;
  static const inPlace = 0.94;

  @override
  State<DialogGrowth> createState() => _DialogGrowthState();
}

class _DialogGrowthState extends State<DialogGrowth> {
  CurvedAnimation? _curve;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final animation = ModalRoute.of(context)?.animation;
    if (animation != _curve?.parent) {
      _curve?.dispose();
      _curve = animation == null
          ? null
          : CurvedAnimation(parent: animation, curve: Ease.curve, reverseCurve: Curves.easeIn);
    }
  }

  @override
  void dispose() {
    _curve?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final curve = _curve;
    if (curve == null || Motion.reduced) return widget.child;
    final origin = widget.origin;
    var alignment = Alignment.center;
    final size = MediaQuery.sizeOf(context);
    if (origin != null && size.width > 0 && size.height > 0) {
      // The dialog's route fills the window, short of the safe area at most.
      alignment = Alignment((origin.dx / size.width * 2 - 1).clamp(-1.0, 1.0),
          (origin.dy / size.height * 2 - 1).clamp(-1.0, 1.0));
    }
    return ScaleTransition(
      alignment: alignment,
      scale: Tween(begin: origin == null ? DialogGrowth.inPlace : DialogGrowth.fromPress, end: 1.0)
          .animate(curve),
      child: widget.child,
    );
  }
}
