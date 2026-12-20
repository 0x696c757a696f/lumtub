// The hand-made play queue on the watch page's Up next tab
// (lib/ui/play_queue_panel.dart).
import {Scroll, Text, View} from 'nsh';
import type {VideoSummary} from 'lumtub-native';
import {tr, trn} from '../app/l10n';
import {
  clearQueue,
  moveQueued,
  openQueued,
  playQueue,
  removeQueued,
} from '../app/queue';
import {say} from '../app/say';
import {Button, space, type, VideoRow} from '../ui';

/** Takes [change] back: puts the queue as it was before it. */
function undoable(done: string, change: () => void): void {
  const before = playQueue();
  change();
  say(done, {label: tr('Undo'), run: () => playQueue.set(before)});
}

/** The queued videos, each removed or moved up or down, and Clear all. */
export function PlayQueuePanel() {
  return (
    <View style={{paddingBottom: space.lg}}>
      <View
        style={{
          flexDirection: 'row',
          alignItems: 'center',
          gap: space.sm,
          paddingHorizontal: space.sm,
        }}
      >
        <Text
          role="header"
          class="text-foreground"
          style={{fontSize: type.title, fontWeight: '600'}}
        >
          {tr('Play queue')}
        </Text>
        <Text class="text-muted-foreground" style={{fontSize: type.caption}}>
          {trn(playQueue().length, '{0} video', '{0} videos')}
        </Text>
        <View style={{flex: 1}} />
        <Button
          label={tr('Clear all')}
          variant="ghost"
          size="sm"
          onPress={() => undoable(tr('Cleared the play queue'), clearQueue)}
        />
      </View>
      <Scroll style={{maxHeight: 320}}>
        <Each of={playQueue()} key={(v: VideoSummary) => v.id}>
          {(video, i) => (
            <View style={{flexDirection: 'row', alignItems: 'center'}}>
              <View style={{flex: 1}}>
                <VideoRow video={video()} onOpen={openQueued} />
              </View>
              <Button
                label={tr('Remove from queue')}
                accessibilityLabel={`${tr('Remove from queue')}: ${video().title}`}
                icon="x"
                iconOnly
                variant="ghost"
                size="sm"
                onPress={() =>
                  undoable(tr('Removed from the play queue'), () =>
                    removeQueued(video().id),
                  )
                }
              />
              <Button
                label={tr('Move up')}
                accessibilityLabel={`${tr('Move up')}: ${video().title}`}
                icon="caretUp"
                iconOnly
                variant="ghost"
                size="sm"
                disabled={i() === 0}
                onPress={() => moveQueued(i(), i() - 1)}
              />
              <Button
                label={tr('Move down')}
                accessibilityLabel={`${tr('Move down')}: ${video().title}`}
                icon="caretDown"
                iconOnly
                variant="ghost"
                size="sm"
                disabled={i() === playQueue().length - 1}
                onPress={() => moveQueued(i(), i() + 1)}
              />
            </View>
          )}
        </Each>
      </Scroll>
    </View>
  );
}
