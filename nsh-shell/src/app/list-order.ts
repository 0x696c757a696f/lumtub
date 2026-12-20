// The orders of the playlists, a list's videos and the subscription groups
// (lib/list_order.dart): the lists kept in the order they were made or
// arranged, in the order chosen.
import {ListOrder, type VideoSummary} from 'lumtub-native';
import {REMOTE, type Playlist} from './playlists';

const names = new Intl.Collator(undefined, {
  numeric: true,
  sensitivity: 'base',
});

/** [list] sorted by [key], ascending, those without one last; ties keep
 * their places. */
function sortedBy<T>(list: T[], key: (item: T) => number | string | null): T[] {
  const keyed = list.map((item, at) => ({item, at, key: key(item)}));
  keyed.sort((a, b) => {
    if (a.key === b.key) return a.at - b.at;
    if (a.key === null) return 1;
    if (b.key === null) return -1;
    if (typeof a.key === 'string' || typeof b.key === 'string')
      return names.compare(String(a.key), String(b.key)) || a.at - b.at;
    return a.key - b.key || a.at - b.at;
  });
  return keyed.map(k => k.item);
}

/** [lists] in [order] (`orderPlaylists`); a list's id is the time it was
 * made, and copies of YouTube's lists have none. */
export function orderPlaylists(lists: Playlist[], order: string): Playlist[] {
  switch (order) {
    case 'name':
      return sortedBy(lists, l => l.name);
    case 'created':
      return sortedBy(lists, l => {
        const made = l.id.startsWith(REMOTE)
          ? NaN
          : parseInt(l.id.split('-')[1] ?? '', 36);
        return Number.isNaN(made) ? null : -made;
      });
    case 'size':
      return sortedBy(lists, l => -l.items.length);
    default:
      return lists;
  }
}

/** [items] in [order] (`orderVideos`): longest first, or by title. */
export function orderVideos(
  items: VideoSummary[],
  order: string,
): VideoSummary[] {
  switch (order) {
    case 'duration':
      return sortedBy(items, v => (v.seconds == null ? null : -v.seconds));
    case 'title':
      return sortedBy(items, v => v.title);
    default:
      return items;
  }
}

/** A subscription group: a name and the followed channels in it, by id. */
interface Named {
  name: string;
  channels: string[];
}

/** [groups] in [order] (`orderGroups`); [rank] places each channel by its
 * newest video in the feed, 0 for the newest. */
export function orderGroups<T extends Named>(
  groups: T[],
  order: string,
  rank: Map<string, number>,
): T[] {
  switch (order) {
    case 'name':
      return sortedBy(groups, g => g.name);
    case 'size':
      return sortedBy(groups, g => -g.channels.length);
    case 'recent':
      return sortedBy(groups, g => {
        const ranks = g.channels
          .map(id => rank.get(id))
          .filter((at): at is number => at !== undefined);
        return ranks.length > 0 ? Math.min(...ranks) : null;
      });
    default:
      return groups;
  }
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
