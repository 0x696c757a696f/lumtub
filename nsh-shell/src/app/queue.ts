// The play queue, the list the playing video was opened from, and what plays
// next (lib/play_queue.dart, lib/playing_list.dart, lib/app/queue_actions.dart).
// Kept for the session only, as the Flutter app's.
import {reflow} from './reflow';
import {signal} from 'nsh';
import {Queue, type VideoSummary} from 'lumtub-native';
import {remember} from './history';
import {tr} from './l10n';
import {
  navigate,
  page,
  playing,
  playingAt,
  playingLength,
  previousPage,
} from './nav';
import {playFrom} from './progress';
import type {PlayOrder} from './preferences';
import {say} from './say';

/** A playlist being played through, its videos in the order they play. */
export interface PlayingList {
  id: string;
  title: string;
  items: VideoSummary[];
}

/** Videos lined up by hand (Play next, Add to play queue); they play after
 * the current video, before the list it came from. */
export const playQueue = signal<VideoSummary[]>([]);
/** The list the playing video was opened from. */
export const queue = signal<VideoSummary[]>([]);
/** The playlist the playing video was opened from, when it was one. */
export const playingList = signal<PlayingList | undefined>(undefined);

/** Video [id] by the little a saved list keeps of it, for [openVideo]. */
export function videoOf(id: string, title: string, channel = ''): VideoSummary {
  return {
    id,
    kind: 'video',
    title: title || id,
    channel,
    channelId: '',
    live: false,
    members: false,
    length: '',
    count: '',
    thumbnail: `https://i.ytimg.com/vi/${id}/mqdefault.jpg`,
  };
}

/** The id of the video playing now. */
function currentId(): string | undefined {
  const now = playing();
  if (!now) return undefined;
  return 'video' in now ? now.video.id : undefined;
}

/** The list and queue of a watch page left for another video. */
const left = new WeakMap<object, [VideoSummary[], PlayingList | undefined]>();

/** Where its video was then; none within 5 s of the end, which starts over. */
const stopped = new WeakMap<object, [string, number]>();

function keepLeft(): void {
  const now = page();
  left.set(now, [queue(), playingList()]);
  const id = currentId();
  const [at, length] = [playingAt(), playingLength()];
  if (id && at > 0 && !(length > 0 && at > length - 5))
    stopped.set(now, [id, at]);
  else stopped.delete(now);
}

/** Gives the watch page [entry], gone back to, the queue and place it had,
 * also in incognito or without saved positions. */
export function restoreQueue(entry: object): void {
  const place = stopped.get(entry);
  if (place) playFrom(...place);
  const kept = left.get(entry);
  if (!kept) return;
  queue.set(kept[0]);
  playingList.set(kept[1]);
}

/** Plays the list [id] in [items]' order, when it is the one playing. */
export function followOrder(
  id: string,
  items: (now: VideoSummary[]) => VideoSummary[],
): void {
  const list = playingList();
  if (list?.id !== id) return;
  const next = items(list.items);
  playingList.set({...list, items: next});
  queue.set(next);
}

/** Whether the video that ends is played again from its start, by [order]. */
export function replaysAfterEnd(order: PlayOrder): boolean {
  const [queued, after, listed] = [playQueue(), upNext(), queue()];
  return (
    Queue.afterEnd(order, queued.length, after.length, listed.length, 0) ===
    'replay'
  );
}

/** What is likely played next, without taking it from the queue. */
export function peekNext(): VideoSummary | undefined {
  return playQueue()[0] ?? upNext()[0];
}

/** The video before the playing one in [queue], when it has one. */
function previousInQueue(): VideoSummary | undefined {
  const at = Queue.before(idsOf(queue()), currentId() ?? '');
  return at == null ? undefined : queue()[at];
}

/** Whether one was played before the playing video or comes before it in
 * its list (`hasPrevious`). */
export function hasPrevious(): boolean {
  // The videos played change as another one plays, which the queue reads.
  const listed = previousInQueue() !== undefined;
  return Queue.hasPrevious() || listed;
}

/** Plays the video played before this one, else the one before it in the
 * list (`playPrevious`). */
export function openPrevious(): void {
  const video = Queue.previous() ?? previousInQueue();
  if (video) openVideo(video, undefined, true);
}

/** Opens [video] on the watch page; [from] is the list it was picked from
 * and becomes the queue. A playlist opens its page. Going [back] is not a
 * new step. */
export function openVideo(
  video: VideoSummary,
  from?: VideoSummary[],
  back = false,
): void {
  if (video.kind === 'playlist') {
    navigate({name: 'youtubePlaylist', playlist: video});
    return;
  }
  const now = playing();
  if (!back && now && 'video' in now && now.video.id !== video.id) {
    Queue.played(now.video);
  }
  remember(video);
  if (page().name === 'watch') keepLeft();
  if (from) {
    playingList.set(undefined);
    queue.set(from);
  }
  navigate({name: 'watch', video});
}

/** Plays [list], from [start] or its first video (`playList`). */
export function openList(list: PlayingList, start?: VideoSummary): void {
  if (list.items.length === 0) return;
  if (page().name === 'watch') keepLeft();
  const before = left.get(page());
  playingList.set(list);
  queue.set(list.items);
  openVideo(start ?? list.items[0]);
  // [openVideo] kept the new list for the page left: the old one is its own.
  if (before) left.set(previousPage()!, before);
}

/** [list] in the order [places] give, which name places in [list], and the
 * one after its last as [extra]. */
function arranged(
  list: VideoSummary[],
  places: number[],
  extra?: VideoSummary,
): VideoSummary[] {
  const all = extra ? [...list, extra] : list;
  return places.map(at => all[at]);
}

const idsOf = (list: VideoSummary[]) => list.map(v => v.id);

/** The videos after the playing one in [queue], or all of it when the
 * playing video came from elsewhere (`upNext`). */
export function upNext(): VideoSummary[] {
  const id = currentId();
  if (!id) return [];
  return queue().slice(Queue.upNext(idsOf(queue()), id));
}

/** [queue] without [ids], but for the video playing (`_leaveUpNext`). */
function leaveUpNext(ids: string[]): void {
  const kept = Queue.leave(idsOf(queue()), ids, currentId() ?? '');
  if (kept.length !== queue().length) queue.set(arranged(queue(), kept));
}

/** Puts [video] first in the play queue (`queueNext`). */
export function queueNext(video: VideoSummary): void {
  const {order, status} = Queue.enqueue(idsOf(playQueue()), video.id, true);
  if (status === 'full') {
    say(tr('The play queue is full'));
    return;
  }
  playQueue.set(arranged(playQueue(), order, video));
  leaveUpNext([video.id]);
  say(tr('Will play after the current video'));
}

/** Puts [video] last in the play queue (`queueLast`). */
export function queueLast(video: VideoSummary): void {
  const {order, status} = Queue.enqueue(idsOf(playQueue()), video.id, false);
  if (status === 'full') {
    say(tr('The play queue is full'));
    return;
  }
  playQueue.set(arranged(playQueue(), order, video));
  leaveUpNext([video.id]);
  say(
    status === 'added'
      ? tr('Added to the play queue')
      : tr('The play queue already has this video'),
  );
}

export function removeQueued(id: string): void {
  reflow();
  playQueue.set(playQueue().filter(v => v.id !== id));
}

export function clearQueue(): void {
  playQueue.set([]);
}

/** Moves the queued video at [from] to [to] (`moveQueued`). */
export function moveQueued(from: number, to: number): void {
  playQueue.set(
    arranged(playQueue(), Queue.moved(playQueue().length, from, to)),
  );
}

/** Takes [id] off Up next: the list the video came from goes on without it. */
export function removeFromUpNext(id: string): void {
  leaveUpNext([id]);
}

/** Takes the videos of the channel [id] called [name] off Up next, once it
 * is blocked or not to be recommended (`dropChannelFromUpNext`). */
export function dropChannelFromUpNext(id: string, name: string): void {
  const ids = Queue.ofChannel(queue(), id, name);
  if (ids.length > 0) leaveUpNext(ids);
}

/** Takes [video], or the first queued video, off the play queue and puts it
 * after the playing video in [queue], so the list carries on after it
 * (`playQueued`); none when nothing is queued. */
function takeQueued(video?: VideoSummary): VideoSummary | undefined {
  const next = video ?? playQueue()[0];
  if (!next) return undefined;
  removeQueued(next.id);
  const places = Queue.taken(idsOf(queue()), currentId() ?? '', next.id);
  if (places) queue.set(arranged(queue(), places, next));
  return next;
}

/** Plays the queued [video] now. */
export function openQueued(video: VideoSummary): void {
  openVideo(takeQueued(video) ?? video);
}

/** Whether something plays after the playing video (`hasNext`). */
export function hasNext(related: VideoSummary[]): boolean {
  return Queue.hasNext(playQueue().length, upNext().length, related.length);
}

/** Whether another video plays once this one ends, by [order]
 * (`stopsAfterEnd`). */
export function goesOn(order: PlayOrder, related: VideoSummary[]): boolean {
  return Queue.goesOn(
    order,
    playQueue().length,
    upNext().length,
    related.length,
  );
}

/** The video [source] names, as `Queue.next` and `Queue.afterEnd` name it;
 * the related videos become the queue. */
function fromSource(
  source: string,
  related: VideoSummary[],
): VideoSummary | undefined {
  switch (source) {
    case 'queued':
      return takeQueued();
    case 'next':
      return upNext()[0];
    case 'first':
      return queue()[0];
    case 'related':
      playingList.set(undefined);
      queue.set(related);
      return related[0];
    default:
      return undefined;
  }
}

/** The next video for the Next button (`playNext`): the play queue, then
 * Up next, then the related videos, which become the queue. */
export function nextVideo(related: VideoSummary[]): VideoSummary | undefined {
  return fromSource(
    Queue.next(playQueue().length, upNext().length, related.length),
    related,
  );
}

/** What plays once the video ends, by [order] (`_playAfterEnd`). */
export function afterEnd(
  order: PlayOrder,
  related: VideoSummary[],
): VideoSummary | undefined {
  return fromSource(
    Queue.afterEnd(
      order,
      playQueue().length,
      upNext().length,
      queue().length,
      related.length,
    ),
    related,
  );
}
