// 弹幕 for the video playing (lib/app/chat_actions.dart `_syncDanmaku`):
// its chat flies across the picture, or, on a video without one, the
// comments that name a moment of it.
import {cleanup, computed, effect, signal, untracked} from 'nsh';
import {Chat, type ChatLine} from 'lumtub-native';
import type {ChatFeed} from './chat';
import {language} from './l10n';
import {chatView, danmaku, danmakuMerge} from './preferences';

/** What the player's `danmakuAdd` reads of each message. */
function bullet(line: ChatLine) {
  return {
    id: line.id,
    kind: line.kind,
    text: line.text,
    amount: line.amount,
    offsetMs: line.offsetMs,
    sentUsec: line.sentUsec,
    parts: line.parts.map(part => ({
      text: part.text,
      picture: part.picture,
    })),
  };
}

/** Flies the chat [feed] through [command] each time the
 * player [ready] says starts; [chat] tells whether it has one, and
 * [seconds] how long it is. */
export function flyBullets(o: {
  /** The video the player holds now; empty for a local file. */
  id: () => string;
  feed: ChatFeed;
  chat: () => boolean;
  seconds: () => number;
  ready: () => unknown;
  command: (name: string, args: object) => void;
}): void {
  const moments = signal<ChatLine[]>([]);
  // The player takes this many at once; a long replay goes in pieces.
  const most = 2000;
  const add = (lines: ChatLine[]) => {
    for (let at = 0; at < lines.length; at += most)
      o.command('danmakuAdd', {
        messages: lines.slice(at, at + most).map(bullet),
      });
  };
  const wanted = () => danmaku().enabled && (o.chat() || danmaku().comments);
  // The comments are read once a video, the first time they are wanted.
  const unflown = computed(() =>
    !o.chat() && danmaku().enabled && danmaku().comments ? o.id() : '',
  );
  let read = '';
  /** Flies the comments' lines page after page, as each comes in. */
  const readMoments = async (id: string) => {
    let more = '';
    do {
      const page = await Chat.moments(id, o.seconds(), language(), more);
      if (read !== id) return;
      moments.set([...moments(), ...page.lines]);
      if (wanted() && !o.chat()) add(page.lines);
      ({more} = page);
    } while (more);
  };
  cleanup(() => (read = ''));
  effect(() => {
    const id = unflown();
    if (!id || id === read) return;
    read = id;
    moments.set([]);
    void untracked(() => readMoments(id)).catch(() => undefined);
  });
  // A new look, or a new chat, starts over with the whole replay; a live
  // chat goes on from what is said next.
  effect(() => {
    o.ready();
    const look = danmaku();
    const chat = o.chat();
    const live = chat && !o.feed.replay();
    chatView();
    const on = wanted();
    o.command('danmaku', {
      on,
      size: look.size,
      seconds: look.seconds,
      area: look.area,
      opacity: look.opacity,
      paid: look.paid,
      merge: danmakuMerge(),
      live,
    });
    if (on && !live) untracked(() => add(chat ? o.feed.messages() : moments()));
  });
  effect(() => {
    const {lines} = o.feed.fresh();
    // A live chat's first batch was said before it was opened: not flown.
    const backlog = untracked(
      () => !o.feed.replay() && o.feed.messages()[0]?.id === lines[0]?.id,
    );
    if (untracked(wanted) && untracked(o.chat) && !backlog) add(lines);
  });
}
