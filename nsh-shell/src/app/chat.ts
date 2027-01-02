// The playing video's live chat or chat replay (lib/app/chat_actions.dart),
// read on the Rust side and taken here as it comes in: the messages for the
// panel beside the video, and each new batch for 弹幕.
import {cleanup, effect, signal, untracked, type Signal} from 'nsh';
import {Chat, type ChatLine, type Pinned} from 'lumtub-native';
import {language} from './l10n';
import {chatView} from './preferences';

export type {Pinned};

/** How often what came in is taken, from a live chat and from a replay,
 * whose list is long to redraw. */
const TAKE_EVERY = 300;
const TAKE_REPLAY_EVERY = 1000;

export interface ChatFeed {
  messages: Signal<ChatLine[]>;
  /** A live chat's Super Chats still pinned over it, newest first. */
  ticker: Signal<Pinned[]>;
  /** The newest batch, for 弹幕; `serial` changes with each. */
  fresh: Signal<{serial: number; lines: ChatLine[]}>;
  replay: Signal<boolean>;
  /** A Super Chat came in. */
  paid: Signal<boolean>;
  /** The chat offers Top chat and All messages. */
  views: Signal<boolean>;
  restricted: Signal<string | null>;
  /** The last change of the chat's mode, such as slow mode turned on. */
  mode: Signal<string>;
  loading: Signal<boolean>;
  /** A replay still being read after its first messages. */
  more: Signal<boolean>;
  error: Signal<string | null>;
  /** The video has no public chat. */
  none: Signal<boolean>;
  /** A replay message pressed: where to seek, in seconds. */
  seek: Signal<number | null>;
  retry: () => void;
}

/** Follows the chat of [id] while it is set and the owner lives. */
export function followChat(id: () => string | undefined): ChatFeed {
  const feed: ChatFeed = {
    messages: signal<ChatLine[]>([]),
    ticker: signal<Pinned[]>([]),
    fresh: signal({serial: 0, lines: [] as ChatLine[]}),
    replay: signal(false),
    paid: signal(false),
    views: signal(false),
    restricted: signal<string | null>(null),
    mode: signal(''),
    loading: signal(false),
    more: signal(false),
    error: signal<string | null>(null),
    none: signal(false),
    seek: signal<number | null>(null),
    retry: () => tries.set(tries() + 1),
  };
  const tries = signal(0);
  effect(() => {
    const video = id();
    const all = chatView() === 'all';
    const shown = language();
    tries();
    untracked(() => {
      feed.messages.set([]);
      feed.paid.set(false);
      feed.ticker.set([]);
      feed.mode.set('');
      feed.error.set(null);
      feed.none.set(false);
      feed.loading.set(Boolean(video));
      feed.more.set(false);
    });
    if (!video) return;
    let number: number;
    try {
      number = Chat.open(video, all, shown);
    } catch (error) {
      feed.error.set(String(error));
      feed.loading.set(false);
      return;
    }
    let timer: ReturnType<typeof setTimeout> | undefined;
    const take = () => {
      const update = Chat.take(number);
      // Nothing comes after `done`: the app is then left to rest.
      if (!update.done)
        timer = setTimeout(
          take,
          update.replay ? TAKE_REPLAY_EVERY : TAKE_EVERY,
        );
      feed.replay.set(update.replay);
      feed.views.set(update.views);
      feed.restricted.set(update.restricted ?? null);
      feed.none.set(update.none);
      if (update.error) feed.error.set(update.error);
      if (update.messages.length > 0 || update.answered || update.done)
        feed.loading.set(false);
      feed.more.set(update.replay && !update.done && !feed.loading());
      if (update.repinned) feed.ticker.set(update.pinned);
      if (
        update.messages.length === 0 &&
        update.gone.length === 0 &&
        update.dropped === 0
      )
        return;
      const gone = new Set(update.gone);
      const all = [...feed.messages(), ...update.messages];
      const kept = gone.size > 0 ? all.filter((_, i) => !gone.has(i)) : all;
      feed.messages.set(kept.slice(update.dropped));
      const mode = update.messages.findLast(m => m.kind === 'mode');
      if (mode) feed.mode.set(mode.text);
      if (update.messages.some(m => m.color != null)) feed.paid.set(true);
      if (update.messages.length > 0)
        feed.fresh.set({
          serial: feed.fresh().serial + 1,
          lines: update.messages,
        });
    };
    timer = setTimeout(take, TAKE_EVERY);
    cleanup(() => {
      clearTimeout(timer);
      Chat.close(number);
    });
  });
  return feed;
}
