import 'package:material_ui/material_ui.dart';

import '../app/app_controller.dart';
import '../l10n/l10n.dart';
import 'app_icons.dart';
import 'reflow.dart';
import 'theme.dart';
import 'video_card.dart';

/// The hand-made play queue (see [AppController.playQueue]): reorder by
/// dragging, remove one, clear. Shown at the top of the watch page's
/// up-next list while the queue has videos.
class PlayQueuePanel extends StatelessWidget {
  const PlayQueuePanel({super.key, required this.controller});
  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final items = controller.playQueue.items;
    return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: [
          Padding(
            padding: const EdgeInsetsDirectional.fromSTEB(4, 0, 0, 4),
            child: Row(children: [
              Text(tr('Play queue'),
                  style: context.text.titleMedium?.copyWith(fontWeight: FontWeight.w600)),
              const SizedBox(width: 8),
              Text('${items.length}',
                  style: TextStyle(color: context.colors.outline, fontSize: 12)),
              const Spacer(),
              TextButton(onPressed: controller.clearQueue, child: Text(tr('Clear all'))),
            ]),
          ),
          // A long queue scrolls inside its own box instead of lengthening the page.
          ConstrainedBox(
            constraints: const BoxConstraints(maxHeight: 320),
            // A video taken out lets the ones after it slide up.
            child: ReflowArea(
                change: ReflowArea.of(items.map((item) => item.id), null),
                child: ReorderableListView.builder(
                  shrinkWrap: true,
                  buildDefaultDragHandles: false,
                  itemCount: items.length,
                  onReorderItem: controller.moveQueued,
                  itemBuilder: (context, i) {
                    final item = items[i];
                    return ReflowItem(
                        key: ValueKey(item.id),
                        id: item.id,
                        child: Row(children: [
                          Expanded(
                              child: CompactVideoTile(
                                  item: item,
                                  thumbnails: controller.thumbnailDirectory,
                                  onOpen: () => controller.playQueued(item))),
                          IconButton(
                              tooltip: tr('Remove from queue'),
                              visualDensity: VisualDensity.compact,
                              onPressed: () => controller.removeQueued(item.id),
                              icon: Icon(AppIcons.x, size: 18)),
                          ReorderableDragStartListener(
                              index: i,
                              child: Padding(
                                  padding: const EdgeInsetsDirectional.only(end: 4),
                                  child: Icon(AppIcons.equals, size: 20))),
                        ]));
                  },
                )),
          ),
        ]);
  }
}
