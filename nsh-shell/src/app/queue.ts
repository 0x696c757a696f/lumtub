// The play queue, the list the playing video was opened from, and what plays
// next (lib/play_queue.dart, lib/playing_list.dart, lib/app/queue_actions.dart).
// Kept for the session only, as the Flutter app's.
import {signal} from 'nsh';
import type {VideoSummary} from 'lumtub-native';
import {remember} from './history';
import {tr} from './l10n';
import {navigate, playing} from './nav';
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

/** The id of the video playing now. */
function currentId(): string | undefined {
  const now = playing();
  if (!now) return undefined;
  return 'video' in now ? now.video.id : undefined;
}

/** Opens [video] on the watch page; [from] is the list it was picked from
 * and becomes the queue. A playlist opens its page. */
export function openVideo(video: VideoSummary, from?: VideoSummary[]): void {
  if (video.kind === 'playlist') {
    navigate({name: 'youtubePlaylist', playlist: video});
    return;
  }
  remember(video);
  if (from) {
    playingList.set(undefined);
    queue.set(from);
  }
  navigate({name: 'watch', video});
}

/** Plays [list], from [start] or its first video (`playList`). */
export function openList(list: PlayingList, start?: VideoSummary): void {
  if (list.items.length === 0) return;
  playingList.set(list);
  queue.set(list.items);
  openVideo(start ?? list.items[0]);
}

/** The videos after the playing one in [queue], or all of it when the
 * playing video came from elsewhere (`upNext`). */
export function upNext(): VideoSummary[] {
  const id = currentId();
  if (!id) return [];
  const at = queue().findIndex(v => v.id === id);
  return at < 0 ? queue() : queue().slice(at + 1);
}

/** [queue] without [ids], but for the video playing (`_leaveUpNext`). */
function leaveUpNext(ids: Set<string>): void {
  const id = currentId();
  const kept = queue().filter(v => !ids.has(v.id) || v.id === id);
  if (kept.length !== queue().length) queue.set(kept);
}

/** Puts [video] first in the play queue (`queueNext`). */
export function queueNext(video: VideoSummary): void {
  playQueue.set([video, ...playQueue().filter(v => v.id !== video.id)]);
  leaveUpNext(new Set([video.id]));
  say(tr('Will play after the current video'));
}

/** Puts [video] last in the play queue (`queueLast`). */
export function queueLast(video: VideoSummary): void {
  const added = !playQueue().some(v => v.id === video.id);
  if (added) playQueue.set([...playQueue(), video]);
  leaveUpNext(new Set([video.id]));
  say(
    added
      ? tr('Added to the play queue')
      : tr('The play queue already has this video'),
  );
}

export function removeQueued(id: string): void {
  playQueue.set(playQueue().filter(v => v.id !== id));
}

export function clearQueue(): void {
  playQueue.set([]);
}

/** Moves the queued video at [from] to [to] (`moveQueued`). */
export function moveQueued(from: number, to: number): void {
  const next = [...playQueue()];
  if (from < 0 || from >= next.length) return;
  next.splice(
    Math.min(Math.max(to, 0), next.length - 1),
    0,
    ...next.splice(from, 1),
  );
  playQueue.set(next);
}

/** Takes [id] off Up next: the list the video came from goes on without it. */
export function removeFromUpNext(id: string): void {
  leaveUpNext(new Set([id]));
}

/** Takes the videos of the channel [id] called [name] off Up next, once it
 * is blocked or not to be recommended (`dropChannelFromUpNext`). */
export function dropChannelFromUpNext(id: string, name: string): void {
  const ids = new Set(
    queue()
      .filter(v =>
        v.channelId ? v.channelId === id : name && v.channel === name,
      )
      .map(v => v.id),
  );
  if (ids.size > 0) leaveUpNext(ids);
}

/** Takes [video], or the first queued video, off the play queue and puts it
 * after the playing one in [queue], so the list carries on after it
 * (`playQueued`); none when nothing is queued. */
function takeQueued(video?: VideoSummary): VideoSummary | undefined {
  const next = video ?? playQueue()[0];
  if (!next) return undefined;
  removeQueued(next.id);
  const id = currentId();
  const rest = queue().filter(v => v.id !== next.id);
  const at = id ? queue().findIndex(v => v.id === id) : -1;
  if (at >= 0)
    queue.set([...rest.slice(0, at + 1), next, ...rest.slice(at + 1)]);
  return next;
}

/** Plays the queued [video] now. */
export function openQueued(video: VideoSummary): void {
  openVideo(takeQueued(video) ?? video);
}

/** Whether something plays after the playing video (`hasNext`). */
export function hasNext(related: VideoSummary[]): boolean {
  return playQueue().length > 0 || upNext().length > 0 || related.length > 0;
}

/** Whether another video plays once this one ends, by [order]
 * (`stopsAfterEnd`). */
export function goesOn(order: PlayOrder, related: VideoSummary[]): boolean {
  if (playQueue().length > 0) return true;
  switch (order) {
    case 'pause':
      return false;
    case 'listOrder':
      return upNext().length > 0;
    case 'autoPlayRelated':
      return hasNext(related);
    default:
      return true;
  }
}

/** The next video for the Next button (`playNext`): the play queue, then
 * Up next, then the related videos, which become the queue. */
export function nextVideo(related: VideoSummary[]): VideoSummary | undefined {
  const queued = takeQueued();
  if (queued) return queued;
  const rest = upNext();
  if (rest[0]) return rest[0];
  if (related[0]) {
    playingList.set(undefined);
    queue.set(related);
  }
  return related[0];
}

/** What plays once the video ends, by [order] (`_playAfterEnd`). */
export function afterEnd(
  order: PlayOrder,
  related: VideoSummary[],
): VideoSummary | undefined {
  const queued = takeQueued();
  if (queued) return queued;
  switch (order) {
    case 'listOrder':
      return upNext()[0];
    case 'listCycle':
      return upNext()[0] ?? queue()[0];
    case 'autoPlayRelated':
      return nextVideo(related);
    default:
      return undefined;
  }
}
