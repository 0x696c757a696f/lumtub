// The hand-made play queue on the watch page's Up next tab
// (lib/ui/play_queue_panel.dart).
import {Scroll, Text, View} from 'nsh';
import type {VideoSummary} from 'lumtub-native';
import {tr} from '../app/l10n';
import {
  clearQueue,
  moveQueued,
  openQueued,
  playQueue,
  removeQueued,
} from '../app/queue';
import {Button, space, type, VideoRow} from '../ui';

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
          {`${playQueue().length}`}
        </Text>
        <View style={{flex: 1}} />
        <Button
          label={tr('Clear all')}
          variant="ghost"
          size="sm"
          onPress={clearQueue}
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
                icon="x"
                iconOnly
                variant="ghost"
                size="sm"
                onPress={() => removeQueued(video().id)}
              />
              <Button
                label={tr('Drag to reorder')}
                accessibilityLabel={`${tr('Drag to reorder')}: ${video().title}`}
                icon="caretUp"
                iconOnly
                variant="ghost"
                size="sm"
                disabled={i() === 0}
                onPress={() => moveQueued(i(), i() - 1)}
              />
              <Button
                label={tr('Drag to reorder')}
                accessibilityLabel={`${tr('Drag to reorder')}: ${video().title}`}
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
