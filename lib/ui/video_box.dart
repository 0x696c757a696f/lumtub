import 'dart:io';
import 'dart:math';

import 'package:flutter/widgets.dart';

import '../app/app_controller.dart';
import '../device.dart';
import 'danmaku_layer.dart';
import 'pages/watch_page.dart' show androidSubtitleScale, smallSubtitleScale;
import 'video_card.dart' show thumbnailFor;

/// Tells [controller] how large [child], which shows the video, is on
/// screen, so libmpv draws the picture at that size.
class VideoBox extends StatefulWidget {
  const VideoBox(
      {super.key,
      required this.controller,
      required this.child,
      this.smallSubtitles = false,
      this.subtitlesOff,
      this.danmakuOver = true});
  final AppController controller;
  final Widget child;

  /// Subtitles here are sized for a small window, as the mini player and
  /// picture-in-picture draw them.
  final bool smallSubtitles;

  /// Whether subtitles are left out of a box this size: libmpv then draws
  /// none either while this box shows the video.
  final bool Function(Size box)? subtitlesOff;

  /// Whether the 弹幕 go over [child], the video, or under it, its
  /// controls; null draws none here, where a box inside draws them.
  final bool? danmakuOver;

  @override
  State<VideoBox> createState() => _VideoBoxState();
}

class _VideoBoxState extends State<VideoBox> {
  @override
  void dispose() {
    widget.controller.hideVideoIn(this);
    widget.controller.subtitlesOffIn(this, false);
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final ratio = MediaQuery.devicePixelRatioOf(context);
    return LayoutBuilder(builder: (context, constraints) {
      final box = constraints.biggest;
      if (box.isFinite) {
        widget.controller.showVideoIn(this, box * ratio);
        // Subtitles libmpv draws are sized as the Flutter view sizes them here.
        final small = widget.smallSubtitles;
        // Phones (Android and iOS) by the player's height, as YouTube's app: by area
        // against 1080p an upright phone player gets 9 px text.
        final textScale = Platform.isAndroid || Platform.isIOS
            ? androidSubtitleScale(box, Device.captionScale, small)
            : small
                ? smallSubtitleScale(box)
                : sqrt(box.width * box.height / (1920 * 1080));
        widget.controller.subtitleViewChanged(
            box, textScale, small ? (box.shortestSide / 720).clamp(0.3, 1.0) : 1);
        widget.controller.subtitlesOffIn(this, widget.subtitlesOff?.call(box) ?? false);
      }
      final over = widget.danmakuOver;
      if (over == null) return widget.child;
      final danmaku = DanmakuLayer(overlay: widget.controller.danmakuShown);
      return Stack(
          fit: StackFit.expand, children: over ? [widget.child, danmaku] : [danmaku, widget.child]);
    });
  }
}

/// The video's thumbnail where its picture would be while nothing draws
/// one (听视频, a download of the sound only, or the video still opening),
/// instead of a black box; the subtitles stay over it (`Video.still`).
class NoPictureStill extends StatelessWidget {
  const NoPictureStill({super.key, required this.controller});
  final AppController controller;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
        listenable: Listenable.merge([controller.noPictureOf, controller.openingPicture]),
        builder: (context, _) {
          final playing = controller.playing;
          final id = controller.noPictureOf.value ?? controller.openingPicture.value;
          if (id == null || playing == null || playing.id != id) return const SizedBox.shrink();
          return IgnorePointer(
            child: ExcludeSemantics(
              child: RepaintBoundary(
                child: Image(
                  image: thumbnailFor(playing, controller.thumbnailDirectory, width: 640),
                  fit: BoxFit.contain,
                  gaplessPlayback: true,
                  errorBuilder: (_, __, ___) => const SizedBox.shrink(),
                ),
              ),
            ),
          );
        },
      );
}
