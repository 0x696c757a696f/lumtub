// A description's text alone in a window: the app reads a description only
// from YouTube (review/watch.test.tsx).

import {mount, signal, Text, View} from 'nsh';
import {LinkedText} from '../src/ui';

function Linked() {
  const at = signal(-1);
  return (
    <View>
      <Text>
        <LinkedText
          text="Intro 0:05, part two 1:02:03 and 1:75"
          onSeek={seconds => at.set(seconds)}
        />
      </Text>
      <Text>{`at ${at()}`}</Text>
    </View>
  );
}

mount(Linked);
