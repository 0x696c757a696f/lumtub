// The orders of the playlists, a list's videos and the subscription groups
// (lib/list_order.dart): the lists kept in the order they were made or
// arranged, in the order chosen.
import {ListOrder, type VideoSummary} from 'lumtub-native';
import {REMOTE, type Playlist} from './playlists';

/** [list] in the order of [places]. */
function placed<T>(list: T[], places: number[]): T[] {
  return places.map(at => list[at]!);
}

/** [lists] in [order] (`orderPlaylists`). */
export function orderPlaylists(lists: Playlist[], order: string): Playlist[] {
  return placed(
    lists,
    ListOrder.playlists(
      lists.map(l => l.id),
      lists.map(l => l.name),
      lists.map(l => l.items.length),
      order,
      REMOTE,
    ),
  );
}

/** [items] in [order] (`orderVideos`): newest upload first, longest
 * first, or by title. */
export function orderVideos(
  items: VideoSummary[],
  order: string,
): VideoSummary[] {
  return placed(
    items,
    ListOrder.videos(
      items.map(v => v.title),
      items.map(v => v.seconds ?? null),
      items.map(v => v.published ?? null),
      order,
    ),
  );
}

/** A subscription group: a name and the followed channels in it, by id. */
interface Named {
  name: string;
  channels: string[];
}

/** [groups] in [order] (`orderGroups`); [rank] places each channel by its
 * newest video in the feed, its keys newest first. */
export function orderGroups<T extends Named>(
  groups: T[],
  order: string,
  rank: Map<string, number>,
): T[] {
  return placed(
    groups,
    ListOrder.groups(
      groups.map(g => g.name),
      groups.map(g => g.channels),
      order,
      [...rank.keys()],
    ),
  );
}

/** [channels] (kept newest followed first) in [order] (`orderChannels`):
 * [feed] is the channel of each video in the feed, newest first, which
 * places a channel by its newest video; [watched] the channel of each video
 * in the history; channels streaming now ([live]) come first by newest
 * video. */
export function orderChannels<T extends {id: string; name: string}>(
  channels: T[],
  order: string,
  feed: string[],
  watched: string[],
  live: string[],
): T[] {
  return ListOrder.channels(
    channels.map(c => c.id),
    channels.map(c => c.name),
    order,
    feed,
    watched,
    live,
  ).map(at => channels[at]);
}
