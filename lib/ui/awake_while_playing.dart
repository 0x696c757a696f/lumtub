import 'dart:async';

import 'package:flutter/widgets.dart';
import 'package:media_kit/media_kit.dart';

import '../keep_awake.dart';

/// Keeps the display on while [player] plays a picture, for the views that
/// show a video without the full player controls (the mini player and the
/// picture-in-picture window). It takes the place of media_kit's own
/// wakelock, which also held the display on for sound alone and while the
/// window was hidden; [KeepAwake] lets it turn off then.
class AwakeWhilePlaying extends StatefulWidget {
  const AwakeWhilePlaying(
      {super.key, required this.player, required this.audioOnly, required this.child});

  final Player player;
  final bool audioOnly;
  final Widget child;

  @override
  State<AwakeWhilePlaying> createState() => _AwakeWhilePlayingState();
}

class _AwakeWhilePlayingState extends State<AwakeWhilePlaying> {
  StreamSubscription<bool>? _playing;

  @override
  void initState() {
    super.initState();
    _listen();
  }

  @override
  void didUpdateWidget(AwakeWhilePlaying old) {
    super.didUpdateWidget(old);
    if (old.player != widget.player) {
      unawaited(_playing?.cancel());
      _listen();
    } else {
      _apply();
    }
  }

  void _listen() {
    _playing = widget.player.stream.playing.listen((_) => _apply());
    _apply();
  }

  void _apply() => KeepAwake.hold(this, widget.player.state.playing && !widget.audioOnly);

  @override
  void dispose() {
    unawaited(_playing?.cancel());
    KeepAwake.hold(this, false);
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
