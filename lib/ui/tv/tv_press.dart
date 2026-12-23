import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../motion.dart';
import 'tv_layout.dart';

/// Whether [key] is the remote's OK: Select on a TV remote, Enter on a
/// keyboard, A on a game pad.
bool isTvOk(LogicalKeyboardKey key) =>
    key == LogicalKeyboardKey.select ||
    key == LogicalKeyboardKey.enter ||
    key == LogicalKeyboardKey.numpadEnter ||
    key == LogicalKeyboardKey.gameButtonA;

/// Shows that OK is held on the control inside: it sinks a little while
/// the key is down and comes back when it is let go, so a press is seen
/// from the sofa before anything else on the screen answers it
/// (docs/TV.md section 2, states).
///
/// It only watches the keys on their way up from the focused control and
/// never takes them, so the control acts as it did.
class TvPress extends StatefulWidget {
  const TvPress({super.key, required this.child});
  final Widget child;

  @override
  State<TvPress> createState() => _TvPressState();
}

class _TvPressState extends State<TvPress> {
  bool _down = false;

  /// Lets go on its own when the key's release never arrives here, as
  /// when the press opened a page that took the focus.
  Timer? _release;

  void _set(bool down) {
    _release?.cancel();
    _release = down ? Timer(TvLayout.pressShown, () => _set(false)) : null;
    if (down == _down || !mounted) return;
    setState(() => _down = down);
  }

  KeyEventResult _onKey(FocusNode node, KeyEvent event) {
    if (isTvOk(event.logicalKey)) {
      if (event is KeyDownEvent) _set(true);
      if (event is KeyUpEvent) _set(false);
    }
    return KeyEventResult.ignored;
  }

  @override
  void dispose() {
    _release?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Focus(
        canRequestFocus: false,
        skipTraversal: true,
        onKeyEvent: _onKey,
        onFocusChange: (focused) {
          if (!focused) _set(false);
        },
        child: AnimatedScale(
          scale: _down ? TvLayout.pressScale : 1,
          duration: Motion.of(Ease.press),
          curve: Ease.out,
          child: AnimatedOpacity(
            opacity: _down ? TvLayout.pressOpacity : 1,
            duration: Motion.of(Ease.press),
            child: widget.child,
          ),
        ),
      );
}
