// Playlists on this device, as the Flutter app keeps them
// (lib/library_store.dart): Favorites, Watch later and the user's own
// lists, each video once per list, newest first.
import {signal, Storage} from 'nsh';
import type {VideoSummary} from 'lumtub-native';
import {stored} from './history';

export const FAVORITES = 'favorites';
export const WATCH_LATER = 'watch-later';
/** The most videos one list keeps, and the most lists of the user's own. */
export const MAX_ITEMS = 5000;
export const MAX_LISTS = 200;
/** The longest name kept, in characters. */
export const MAX_NAME = 100;
const KEY = 'playlists';

export interface Playlist {
  id: string;
  name: string;
  items: VideoSummary[];
}

/** Favorites and Watch later first (named by the page), then the user's own. */
export const playlists = signal<Playlist[]>([
  {id: FAVORITES, name: '', items: []},
  {id: WATCH_LATER, name: '', items: []},
]);

function write(): void {
  void Storage.setItem(KEY, JSON.stringify(playlists()));
}

function validVideo(v: unknown): v is VideoSummary {
  const e = v as VideoSummary;
  return typeof e?.id === 'string' && typeof e.title === 'string';
}

function validList(l: unknown): l is Playlist {
  const e = l as Playlist;
  return (
    typeof e?.id === 'string' &&
    typeof e.name === 'string' &&
    Array.isArray(e.items)
  );
}

/** Reads the kept lists; entries of the wrong shape are dropped. */
export async function startPlaylists(): Promise<void> {
  const raw = await Storage.getItem(KEY).catch(() => null);
  let kept: Playlist[] = [];
  try {
    const parsed: unknown = raw ? JSON.parse(raw) : [];
    if (Array.isArray(parsed)) {
      kept = parsed.filter(validList).map(l => ({
        ...l,
        name: l.name.slice(0, MAX_NAME),
        items: l.items.filter(validVideo).slice(0, MAX_ITEMS).map(stored),
      }));
    }
  } catch {
    kept = [];
  }
  const fixed = [FAVORITES, WATCH_LATER].map(
    id => kept.find(l => l.id === id) ?? {id, name: '', items: []},
  );
  const own = kept
    .filter(l => l.id !== FAVORITES && l.id !== WATCH_LATER)
    .slice(0, MAX_LISTS);
  playlists.set([...fixed, ...own]);
}

export function playlist(id: string): Playlist | undefined {
  return playlists().find(l => l.id === id);
}

export function contains(id: string, video: string): boolean {
  return playlist(id)?.items.some(v => v.id === video) ?? false;
}

function change(id: string, items: (list: Playlist) => VideoSummary[]): void {
  playlists.set(
    playlists().map(l =>
      l.id === id ? {...l, items: items(l).slice(0, MAX_ITEMS)} : l,
    ),
  );
  write();
}

/** Takes every video out of list [id] (`clearWatchLater`). */
export function clear(id: string): void {
  change(id, () => []);
}

export function add(id: string, video: VideoSummary): void {
  change(id, l => [video, ...l.items.filter(v => v.id !== video.id)]);
}

export function remove(id: string, video: string): void {
  change(id, l => l.items.filter(v => v.id !== video));
}

/** Adds [video] to list [id], or takes it out when it is there. */
export function toggle(id: string, video: VideoSummary): void {
  if (contains(id, video.id)) remove(id, video.id);
  else add(id, video);
}

/** Makes a list of the user's own; none when the name is empty or there
 * are MAX_LISTS already. */
export function create(name: string): Playlist | undefined {
  const trimmed = name.trim().slice(0, MAX_NAME);
  if (!trimmed || playlists().length - 2 >= MAX_LISTS) return undefined;
  const list = {
    id: `list-${Date.now().toString(36)}-${Math.floor(Math.random() * 1e6).toString(36)}`,
    name: trimmed,
    items: [],
  };
  playlists.set([...playlists(), list]);
  write();
  return list;
}

export function rename(id: string, name: string): void {
  const trimmed = name.trim().slice(0, MAX_NAME);
  if (!trimmed || id === FAVORITES || id === WATCH_LATER) return;
  playlists.set(
    playlists().map(l => (l.id === id ? {...l, name: trimmed} : l)),
  );
  write();
}

export function deleteList(id: string): void {
  if (id === FAVORITES || id === WATCH_LATER) return;
  playlists.set(playlists().filter(l => l.id !== id));
  write();
}

/** What the ids of the copies of the YouTube account's playlists start with
 * (`remotePlaylistPrefix`). */
export const REMOTE = 'yt:';

/** Replaces the copies of the account's playlists with [lists], each a
 * YouTube playlist's id, name and videos (`mirrorRemotePlaylists`); copies of
 * playlists deleted on YouTube go too, unless [keepOthers]. The user's own
 * lists are not touched. */
export function mirrorRemote(
  lists: {id: string; name: string; items: VideoSummary[]}[],
  keepOthers = false,
): void {
  const copies = lists.map(l => ({
    id: `${REMOTE}${l.id}`,
    name: l.name.slice(0, MAX_NAME),
    items: l.items.slice(0, MAX_ITEMS),
  }));
  const rest = playlists().filter(
    l =>
      !l.id.startsWith(REMOTE) || keepOthers || copies.some(c => c.id === l.id),
  );
  const next = rest.map(l => copies.find(c => c.id === l.id) ?? l);
  playlists.set([
    ...next,
    ...copies.filter(c => !rest.some(l => l.id === c.id)),
  ]);
  write();
}

/** Keeps the user's lists in [ids] order, after Favorites and Watch later
 * (`arrangePlaylists`); a list missing from [ids] stays at the end, one
 * gone is dropped. */
export function arrangeLists(ids: string[]): void {
  const own = playlists().slice(2);
  const named = new Set(ids);
  playlists.set([
    ...playlists().slice(0, 2),
    ...ids.flatMap(id => own.filter(l => l.id === id)),
    ...own.filter(l => !named.has(l.id)),
  ]);
  write();
}

/** Keeps the videos of list [id] in [order] (`arrangeVideos`); a video
 * missing from [order] stays at the end, one gone is dropped. */
export function arrangeVideos(id: string, order: VideoSummary[]): void {
  change(id, list => {
    const named = new Set(order.map(v => v.id));
    const now = new Set(list.items.map(v => v.id));
    return [
      ...order.filter(v => now.has(v.id)),
      ...list.items.filter(v => !named.has(v.id)),
    ];
  });
}
