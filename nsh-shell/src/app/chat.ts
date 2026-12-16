// The playing video's live chat or chat replay (lib/app/chat_actions.dart),
// read on the Rust side and taken here once a second: the messages for the
// panel beside the video, and each new batch for 弹幕.
import {cleanup, effect, signal, untracked, type Signal} from 'nsh';
import {Chat, type ChatLine} from 'lumtub-native';
import {chatView} from './preferences';

/** How often what came in is taken. */
const TAKE_EVERY = 1000;
/** The most messages of a live chat kept; a replay keeps all it reads. */
const MAX_LIVE = 5000;

/** A Super Chat pinned until a time, in milliseconds since 1970. */
export interface Pinned {
  line: ChatLine;
  until: number;
}

/** Most pinned Super Chats kept. */
const MAX_PINNED = 50;

export interface ChatFeed {
  messages: Signal<ChatLine[]>;
  /** A live chat's Super Chats still pinned over it, newest first. */
  ticker: Signal<Pinned[]>;
  /** The newest batch, for 弹幕; `serial` changes with each. */
  fresh: Signal<{serial: number; lines: ChatLine[]}>;
  replay: Signal<boolean>;
  /** The chat offers Top chat and All messages. */
  views: Signal<boolean>;
  restricted: Signal<string | null>;
  loading: Signal<boolean>;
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
    views: signal(false),
    restricted: signal<string | null>(null),
    loading: signal(false),
    error: signal<string | null>(null),
    none: signal(false),
    seek: signal<number | null>(null),
    retry: () => tries.set(tries() + 1),
  };
  const tries = signal(0);
  effect(() => {
    const video = id();
    const all = chatView() === 'all';
    tries();
    untracked(() => {
      feed.messages.set([]);
      feed.ticker.set([]);
      feed.error.set(null);
      feed.none.set(false);
      feed.loading.set(Boolean(video));
    });
    if (!video) return;
    let number: number;
    try {
      number = Chat.open(video, all);
    } catch (error) {
      feed.error.set(String(error));
      feed.loading.set(false);
      return;
    }
    const take = () => {
      const update = Chat.take(number);
      feed.replay.set(update.replay);
      feed.views.set(update.views);
      feed.restricted.set(update.restricted ?? null);
      feed.none.set(update.none);
      if (update.error) feed.error.set(update.error);
      if (update.messages.length > 0 || update.done) feed.loading.set(false);
      const gone = new Set(update.removed);
      const goneAuthors = new Set(update.removedAuthors);
      const kept = (m: ChatLine) =>
        !gone.has(m.id) && !goneAuthors.has(m.authorId);
      if (
        update.messages.length === 0 &&
        gone.size === 0 &&
        goneAuthors.size === 0
      )
        return;
      const all = [
        ...feed.messages().filter(kept),
        ...update.messages.filter(kept),
      ];
      if (!update.replay) {
        const now = Date.now();
        const pinned: Pinned[] = [
          ...update.messages
            .filter(m => kept(m) && m.tickerSeconds != null)
            .reverse()
            .map(line => ({line, until: now + line.tickerSeconds! * 1000})),
          ...feed.ticker().filter(p => p.until > now && kept(p.line)),
        ];
        feed.ticker.set(pinned.slice(0, MAX_PINNED));
      }
      feed.messages.set(update.replay ? all : all.slice(-MAX_LIVE));
      if (update.messages.length > 0)
        feed.fresh.set({
          serial: feed.fresh().serial + 1,
          lines: update.messages,
        });
    };
    const timer = setInterval(take, TAKE_EVERY);
    cleanup(() => {
      clearInterval(timer);
      Chat.close(number);
    });
  });
  return feed;
}
