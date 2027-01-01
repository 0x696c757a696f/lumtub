// The subtitle list alone in a window: the app reads the lines only from a
// video that plays (review/watch.test.tsx).

import {mount, signal, View} from 'nsh';
import {SubtitleLines} from '../src/features/subtitle-list';
import {Button} from '../src/ui';

function Lines() {
  const second = signal(-1);
  return (
    <View style={{width: 400, height: 600}}>
      <Button label="Fewer lines" onPress={() => second.set(1)} />
      <SubtitleLines
        of={{id: 'aaaaaaaaaaa', source: 0, first: 0, second: second()}}
        position={second() < 0 ? 590 : 0}
        onSeek={() => undefined}
        onClose={() => undefined}
      />
    </View>
  );
}

mount(Lines);
