// The hand-made play queue on the watch page's Up next tab
// (lib/ui/play_queue_panel.dart).
import {Text, View} from 'nsh';
import {tr} from '../app/l10n';
import {
  clearQueue,
  moveQueued,
  openQueued,
  playQueue,
  removeQueued,
} from '../app/queue';
import {say} from '../app/say';
import {
  Button,
  fingers,
  ReorderList,
  smallRowHeight,
  space,
  type,
  VideoRow,
} from '../ui';

/** A long queue scrolls inside its own box instead of lengthening the
 * page. */
const HEIGHT = 320;
/** How large the button that takes a video out is under a finger. */
const REMOVE = 40;

/** Takes [change] back: puts the queue as it was before it. */
function undoable(done: string, change: () => void): void {
  const before = playQueue();
  change();
  say(done, {label: tr('Undo'), run: () => playQueue.set(before)});
}

/** The queued videos, each removed or dragged to another place, and Clear
 * all. */
export function PlayQueuePanel() {
  return (
    <View style={{paddingBottom: space.lg}}>
      <View
        style={{
          minHeight: 44,
          flexDirection: 'row',
          alignItems: 'center',
          gap: space.sm,
          paddingLeft: space.xs,
          paddingBottom: space.xs,
        }}
      >
        <Text
          role="header"
          class="text-foreground"
          style={{fontSize: type.title, fontWeight: '600'}}
        >
          {tr('Play queue')}
        </Text>
        <Text
          class="text-muted-foreground"
          style={{flex: 1, fontSize: type.caption}}
        >
          {String(playQueue().length)}
        </Text>
        <Button
          label={tr('Clear all')}
          variant="ghost"
          size="sm"
          onPress={() => undoable(tr('Cleared the play queue'), clearQueue)}
        />
      </View>
      <ReorderList
        atEnd
        items={playQueue()}
        keyOf={video => video.id}
        labelOf={video => video.title}
        rowHeight={smallRowHeight()}
        height={Math.min(HEIGHT, playQueue().length * smallRowHeight())}
        onMove={moveQueued}
        row={video => (
          <>
            <View style={{flex: 1}}>
              <VideoRow small video={video()} onOpen={openQueued} />
            </View>
            <Button
              label={tr('Remove from queue')}
              accessibilityLabel={`${tr('Remove from queue')}: ${video().title}`}
              icon="x"
              iconOnly
              iconSize={18}
              width={fingers() ? REMOVE : undefined}
              height={fingers() ? REMOVE : undefined}
              variant="ghost"
              size="sm"
              onPress={() =>
                undoable(tr('Removed from the play queue'), () =>
                  removeQueued(video().id),
                )
              }
            />
          </>
        )}
      />
    </View>
  );
}
