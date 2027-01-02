// A live chat's panel alone in a window: the app reads a chat only from
// YouTube (review/watch.test.tsx).

import {mount, signal, View} from 'nsh';
import type {ChatLine} from 'lumtub-native';
import {windowWidth} from '../src/app/stage';
import {ChatPanel} from '../src/features/chat';

const line = (i: number): ChatLine => ({
  id: `m${i}`,
  kind: 'message',
  text: `Message ${i}`,
  author: `@viewer${i}`,
  authorId: `UC${i}`,
  avatar: '',
  amount: '',
  sticker: '',
  parts: [],
});

function Chat() {
  return (
    <View
      style={{flex: 1}}
      onLayout={e => windowWidth.set(e.bounds.size.width)}
    >
      <ChatPanel
        video="test"
        live
        onSeek={() => {}}
        feed={{
          messages: signal<ChatLine[]>([
            {...line(0), kind: 'system', author: '', authorId: ''},
            ...[1, 2, 3].map(line),
          ]),
          ticker: signal([]),
          fresh: signal({serial: 0, lines: []}),
          replay: signal(false),
          paid: signal(false),
          more: signal(false),
          views: signal(false),
          restricted: signal<string | null>(null),
          mode: signal(''),
          loading: signal(false),
          error: signal<string | null>(null),
          none: signal(false),
          seek: signal<number | null>(null),
          retry: () => {},
        }}
      />
    </View>
  );
}

mount(Chat);
