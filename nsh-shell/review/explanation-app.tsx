// The line explanation alone in a window: the app reaches it from a video's
// subtitle list, which needs a subtitled video (App.test.tsx).

import {mount, View} from 'nsh';
import {
  explainLine,
  LineExplanationHost,
} from '../src/features/line-explanation';
import {playing} from '../src/app/nav';
import {Button} from '../src/ui';

const line = (text: string) => () =>
  explainLine({text, title: 'A video', around: [], video: '', at: 0});

function Explanation() {
  return (
    <View style={{width: 900, height: 600}}>
      <Button label="First" onPress={line('The first line.')} />
      <Button label="Second" onPress={line('The second line.')} />
      <Button label="Other video" onPress={() => playing.set(undefined)} />
      <LineExplanationHost />
    </View>
  );
}

playing.set({
  playable: {} as Extract<
    NonNullable<ReturnType<typeof playing>>,
    {playable: unknown}
  >['playable'],
});
mount(Explanation);
