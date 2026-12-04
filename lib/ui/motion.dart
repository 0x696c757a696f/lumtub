import 'dart:ffi';
import 'dart:io';
import 'dart:ui';

import 'package:ffi/ffi.dart';
import 'package:flutter/widgets.dart';

import '../appearance_settings.dart';
import 'frame_pressure.dart';

/// Motion that settles into place: one curve, a short time for colour and
/// opacity, a longer one for size and position.
abstract final class Ease {
  static const curve = Cubic(0.22, 1, 0.36, 1);
  static const fade = Duration(milliseconds: 200);
  static const move = Duration(milliseconds: 320);

  /// Quick settling, for content arriving and a press springing back.
  static const out = Curves.easeOutCubic;
  static const press = Duration(milliseconds: 120);
}

/// Brings [child] in once, when it first appears: it fades in while growing
/// from [scale] to its full size. With animations reduced it only fades in,
/// briefly.
class Entrance extends StatefulWidget {
  const Entrance(
      {required this.child,
      super.key,
      this.duration = Ease.move,
      this.curve = Ease.curve,
      this.scale = 0.92});
  final Duration duration;
  final Curve curve;
  final double scale;
  final Widget child;

  @override
  State<Entrance> createState() => _EntranceState();
}

class _EntranceState extends State<Entrance> with SingleTickerProviderStateMixin {
  late final AnimationController _controller =
      AnimationController(vsync: this, duration: Motion.fade(widget.duration));
  late final Animation<double> _opacity = CurvedAnimation(parent: _controller, curve: widget.curve);
  late final Animation<double> _scale =
      Tween(begin: Motion.reduced ? 1.0 : widget.scale, end: 1.0).animate(_opacity);

  @override
  void initState() {
    super.initState();
    if (_controller.duration == Duration.zero) {
      _controller.value = 1;
    } else {
      _controller.forward();
    }
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) =>
      FadeTransition(opacity: _opacity, child: ScaleTransition(scale: _scale, child: widget.child));
}

/// 减少动画 for the whole app: page changes, expanding sections and hover
/// effects finish at once. Animations that carry meaning while waiting,
/// such as progress indicators, keep running.
abstract final class Motion {
  static bool reduced = false;

  /// 低占用模式: nothing moves or fades at all, not even [quiet] fades.
  static bool still = false;

  /// How long a change takes with animations reduced: no movement or
  /// growing, only a short fade from the old state to the new.
  static const quiet = Duration(milliseconds: 150);

  /// Applies [preference]; for [MotionPreference.system], Windows' “Show
  /// animations in Windows” setting, or the platform's reduce-motion one.
  /// [lowResource] (低占用模式) leaves out even the short fades.
  static void update(MotionPreference preference, {bool lowResource = false}) {
    still = lowResource;
    reduced = lowResource ||
        switch (preference) {
          MotionPreference.reduced => true,
          MotionPreference.full => false,
          MotionPreference.system => systemPrefersReduced(),
        };
  }

  /// [duration], or none when animations are reduced, or for now while
  /// frames keep running late ([FramePressure]).
  static Duration of(Duration duration) => reduced || FramePressure.on ? Duration.zero : duration;

  /// For a change of what is shown that only fades: [duration], or [quiet]
  /// when animations are reduced, so the change is still seen as one; none
  /// in 低占用模式 or while frames run late.
  static Duration fade(Duration duration) => still || FramePressure.on
      ? Duration.zero
      : reduced
          ? quiet
          : duration;

  /// Scrolls [controller] to [offset], with a short animation unless
  /// animations are reduced.
  static Future<void> scrollTo(ScrollController controller, double offset,
      {Duration duration = const Duration(milliseconds: 220), Curve curve = Ease.curve}) async {
    if (reduced) return controller.jumpTo(offset);
    return controller.animateTo(offset, duration: duration, curve: curve);
  }

  static final _systemParametersInfo = Platform.isWindows
      ? DynamicLibrary.open('user32.dll').lookupFunction<
          Int32 Function(Uint32, Uint32, Pointer<Int32>, Uint32),
          int Function(int, int, Pointer<Int32>, int)>('SystemParametersInfoW')
      : null;
  static const _spiGetClientAreaAnimation = 0x1042;

  static bool systemPrefersReduced() {
    final call = _systemParametersInfo;
    if (call != null) {
      final value = calloc<Int32>();
      try {
        if (call(_spiGetClientAreaAnimation, 0, value, 0) != 0) return value.value == 0;
      } finally {
        calloc.free(value);
      }
    }
    return PlatformDispatcher.instance.accessibilityFeatures.disableAnimations;
  }
}

/// For an [Image]'s frameBuilder: a picture loaded from disk or the network
/// fades in, over [under] when given; one already in memory is there at once.
Widget fadeInFrame(Widget child, int? frame, bool sync, {Widget? under}) {
  if (sync) return child;
  final picture = AnimatedOpacity(
      opacity: frame == null ? 0 : 1,
      duration: Motion.of(Ease.fade),
      curve: Ease.out,
      child: child);
  return under == null ? picture : Stack(fit: StackFit.expand, children: [under, picture]);
}
