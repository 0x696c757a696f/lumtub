import 'dart:io';

import 'package:material_ui/material_ui.dart';

import '../../models.dart';
import '../motion.dart';
import '../theme.dart';
import '../video_card.dart';
import 'tv_layout.dart';
import 'tv_video_card.dart' show tvFocusedVideo;

/// What the focused card is about, above the rows: its picture large at the
/// right, faded into the page, and its whole title, channel, views, age and
/// why it was picked at the left. Cards themselves stay short, as Google
/// TV's and Netflix's do, and the title is never cut to two lines here.
class TvHero extends StatelessWidget {
  const TvHero({super.key, this.thumbnails, this.reasons, this.first});
  final Directory? thumbnails;
  final Map<String, String>? reasons;

  /// Shown until a card takes focus.
  final VideoItem? first;

  @override
  Widget build(BuildContext context) => SizedBox(
        height: TvLayout.heroHeight,
        child: ValueListenableBuilder(
          valueListenable: tvFocusedVideo,
          builder: (context, focused, _) {
            final item = focused ?? first;
            return AnimatedSwitcher(
              duration: Motion.fade(Ease.fade),
              switchInCurve: Ease.out,
              switchOutCurve: Ease.out,
              child: item == null
                  ? const SizedBox.expand()
                  : _HeroOf(
                      key: ValueKey(item.id),
                      item: item,
                      thumbnails: thumbnails,
                      reason: reasons?[item.id]),
            );
          },
        ),
      );
}

class _HeroOf extends StatelessWidget {
  const _HeroOf({super.key, required this.item, this.thumbnails, this.reason});
  final VideoItem item;
  final Directory? thumbnails;
  final String? reason;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final views = MetaLine.viewsOf(item);
    final age = MetaLine.startOf(item) ?? MetaLine.ageOf(item);
    final facts = [
      if (views != null) views,
      if (age != null) age,
      if (item.durationLabel.isNotEmpty && !item.isLive) item.durationLabel,
    ].join(' · ');
    const pictureWidth = TvLayout.heroHeight * 16 / 9;
    final direction = Directionality.of(context);
    return Stack(fit: StackFit.expand, children: [
      PositionedDirectional(
        end: 0,
        top: 0,
        bottom: 0,
        width: pictureWidth,
        // The picture fades out at its start and its foot, so the text
        // beside it and the rows under it read on the page, whatever the
        // skin draws behind.
        child: ShaderMask(
          blendMode: BlendMode.dstIn,
          shaderCallback: (rect) => LinearGradient(
            begin: AlignmentDirectional.centerStart.resolve(direction),
            end: AlignmentDirectional.centerEnd.resolve(direction),
            colors: const [Color(0x00000000), Color(0xFF000000)],
            stops: const [0, 0.5],
          ).createShader(rect),
          child: ShaderMask(
            blendMode: BlendMode.dstIn,
            shaderCallback: (rect) => const LinearGradient(
              begin: Alignment.bottomCenter,
              end: Alignment.topCenter,
              colors: [Color(0x00000000), Color(0xFF000000)],
              stops: [0, 0.45],
            ).createShader(rect),
            child: Image(
              color: context.pictureWarmth,
              colorBlendMode: BlendMode.multiply,
              image: thumbnailFor(item, thumbnails,
                  width:
                      thumbnailDecodeWidth(pictureWidth, MediaQuery.devicePixelRatioOf(context))),
              fit: BoxFit.cover,
              gaplessPlayback: true,
              errorBuilder: (context, _, __) => const SizedBox.shrink(),
            ),
          ),
        ),
      ),
      Padding(
        padding: const EdgeInsetsDirectional.fromSTEB(
            AppStyle.pagePadding, Space.l, pictureWidth * 0.55, Space.s),
        child: Column(
            mainAxisAlignment: MainAxisAlignment.end,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(item.channel,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: context.text.titleSmall?.copyWith(color: colors.onSurfaceVariant)),
              const SizedBox(height: Space.xs),
              Text(titleFor(item),
                  maxLines: 2,
                  overflow: TextOverflow.ellipsis,
                  style: context.text.headlineMedium?.copyWith(color: colors.onSurface)),
              const SizedBox(height: Space.s),
              Wrap(
                spacing: Space.s,
                runSpacing: Space.xs,
                crossAxisAlignment: WrapCrossAlignment.center,
                children: [
                  if (facts.isNotEmpty)
                    Text(facts,
                        style: context.text.bodyMedium?.copyWith(color: colors.onSurfaceVariant)),
                  if (reason case final reason? when reason.isNotEmpty)
                    ReasonTag(reason, wide: true),
                ],
              ),
            ]),
      ),
    ]);
  }
}
