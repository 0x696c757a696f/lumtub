import 'dart:async';
import 'dart:io';

import 'package:material_ui/material_ui.dart';

import '../../models.dart';
import '../motion.dart';
import '../theme.dart';
import 'tv_layout.dart';
import 'tv_video_card.dart';

/// A row of videos across the page, as TV apps lay out their home pages:
/// left and right move along it, up and down move to the rows above and
/// below. Coming back to a row lands on the card the remote left it on,
/// not on whichever card happens to be nearest.
class TvShelf extends StatefulWidget {
  const TvShelf(
      {super.key,
      required this.title,
      required this.items,
      required this.onOpen,
      this.thumbnails,
      this.onRemove,
      this.removeLabel,
      this.watched});
  final String title;
  final List<VideoItem> items;
  final void Function(VideoItem item) onOpen;
  final Directory? thumbnails;
  final void Function(VideoItem item)? onRemove;
  final String? removeLabel;
  final Map<String, String>? watched;

  @override
  State<TvShelf> createState() => _TvShelfState();
}

class _TvShelfState extends State<TvShelf> {
  final _nodes = <String, FocusNode>{};
  String? _last;

  FocusNode _nodeOf(String id) => _nodes.putIfAbsent(id, FocusNode.new);

  @override
  void didUpdateWidget(TvShelf old) {
    super.didUpdateWidget(old);
    final ids = {for (final item in widget.items) item.id};
    _nodes.removeWhere((id, node) {
      if (ids.contains(id)) return false;
      node.dispose();
      return true;
    });
  }

  @override
  void dispose() {
    for (final node in _nodes.values) {
      node.dispose();
    }
    super.dispose();
  }

  /// The row took focus from outside: hand it to the card left last.
  void _entered(bool focused) {
    if (!focused) return;
    // The whole row, its title too, comes to the top of the page.
    unawaited(Scrollable.ensureVisible(context, duration: Motion.of(Ease.move), curve: Ease.curve));
    final last = _last == null ? null : _nodes[_last];
    if (last == null || last.hasFocus || !(last.context?.mounted ?? false)) return;
    if (FocusManager.instance.primaryFocus case final now? when _nodes.containsValue(now)) {
      if (now != last) last.requestFocus();
    }
  }

  @override
  Widget build(BuildContext context) {
    final scaler = MediaQuery.textScalerOf(context);
    final height =
        TvVideoCard.heightFor(TvLayout.cardWidth, scaler, padding: TvVideoCard.paddingOf(context));
    // Room above and below for a focused card to grow into.
    const grow = TvLayout.gap;
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Padding(
        padding: const EdgeInsetsDirectional.fromSTEB(
            AppStyle.pagePadding, Space.m, AppStyle.pagePadding, 0),
        child: Semantics(
          header: true,
          child: Text(widget.title,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: context.text.titleLarge?.copyWith(color: context.colors.onSurface)),
        ),
      ),
      Focus(
        canRequestFocus: false,
        skipTraversal: true,
        onFocusChange: _entered,
        child: SizedBox(
          height: height + 2 * grow,
          child: ListView.separated(
            scrollDirection: Axis.horizontal,
            padding: const EdgeInsets.symmetric(horizontal: AppStyle.pagePadding, vertical: grow),
            itemCount: widget.items.length,
            separatorBuilder: (_, __) => const SizedBox(width: TvLayout.gap),
            itemBuilder: (context, i) {
              final item = widget.items[i];
              return SizedBox(
                width: TvLayout.cardWidth,
                child: TvVideoCard(
                  key: ValueKey(item.id),
                  item: item,
                  focusNode: _nodeOf(item.id),
                  onFocused: () => _last = item.id,
                  thumbnails: widget.thumbnails,
                  onOpen: () => widget.onOpen(item),
                  onRemove: widget.onRemove == null ? null : () => widget.onRemove!(item),
                  removeLabel: widget.removeLabel,
                  watched: widget.watched?[item.id],
                ),
              );
            },
          ),
        ),
      ),
    ]);
  }
}
