// Playlists on this device, as the Flutter app keeps them
// (lib/library_store.dart): Favorites, Watch later and the user's own
// lists, each video once per list, newest first.
import {computed, signal, Storage} from 'nsh';
import {type Playlist, Playlists, type VideoSummary} from 'lumtub-native';
import {tr} from './l10n';
import {followOrder} from './queue';
import {say} from './say';
import {keep} from './keep';

export type {Playlist};

export const FAVORITES = 'favorites';
export const WATCH_LATER = 'watch-later';
const KEY = 'playlists';

/** Favorites and Watch later first (named by the page), then the user's own. */
export const playlists = signal<Playlist[]>(Playlists.parse(''));

function write(): void {
  void keep(KEY, JSON.stringify(playlists()));
}

/** Reads the kept lists. */
export async function startPlaylists(): Promise<void> {
  const raw = await Storage.getItem(KEY).catch(() => null);
  playlists.set(Playlists.parse(raw ?? ''));
}

export function playlist(id: string): Playlist | undefined {
  return playlists().find(l => l.id === id);
}

export function contains(id: string, video: string): boolean {
  return playlist(id)?.items.some(v => v.id === video) ?? false;
}

const idsOf = (list: {id: string}[]) => list.map(e => e.id);

/** The entries of [list] at [places], [extra] being after its last. */
function picked<T>(list: T[], places: number[], extra: T[] = []): T[] {
  const all = [...list, ...extra];
  return places.map(at => all[at]);
}

/** [items] with [video] in them once, first or [last]. */
export function withVideo(
  items: VideoSummary[],
  video: VideoSummary,
  last = false,
): VideoSummary[] {
  return picked(items, Playlists.put(idsOf(items), video.id, last), [video]);
}

function change(id: string, items: (list: Playlist) => VideoSummary[]): void {
  playlists.set(
    playlists().map(l => (l.id === id ? {...l, items: items(l)} : l)),
  );
  write();
}

/** Takes every video out of list [id] (`clearWatchLater`). */
export function clear(id: string): void {
  change(id, () => []);
}

export function add(id: string, video: VideoSummary): void {
  // Favorites and Watch later take the newest first, own lists at the end.
  const last = id !== FAVORITES && id !== WATCH_LATER;
  change(id, l => withVideo(l.items, video, last));
}

export function remove(id: string, video: string): void {
  change(id, l => l.items.filter(v => v.id !== video));
}

/** Adds [video] to list [id], or takes it out when it is there. */
export function toggle(id: string, video: VideoSummary): void {
  if (contains(id, video.id)) remove(id, video.id);
  else add(id, video);
}

const laterIds = computed(
  () => new Set(playlist(WATCH_LATER)?.items.map(v => v.id)),
);

/** Whether [video] is in Watch later: one look-up, for every card asks. */
export function savedLater(video: string): boolean {
  return laterIds().has(video);
}

/** Flips [video] in Watch later and says what happened. */
export function saveLater(video: VideoSummary): void {
  const added = !contains(WATCH_LATER, video.id);
  toggle(WATCH_LATER, video);
  say(added ? tr('Added to Watch later') : tr('Removed from Watch later'));
}

/** Makes a list of the user's own, "Untitled playlist" without a name;
 * none when there are too many already. */
export function create(name: string): Playlist | undefined {
  const made = Playlists.create(
    name.trim() || tr('Untitled playlist'),
    playlists().length - 2,
  );
  if (!made) return undefined;
  const list = {...made, items: []};
  playlists.set([...playlists(), list]);
  write();
  return list;
}

export function rename(id: string, name: string): void {
  const kept = Playlists.name(name);
  if (!kept || !Playlists.isOwn(id)) return;
  playlists.set(playlists().map(l => (l.id === id ? {...l, name: kept} : l)));
  write();
}

export function deleteList(id: string): void {
  if (!Playlists.isOwn(id)) return;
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
  const names = Playlists.copyNames(lists.map(l => l.name));
  const copies = lists.map((l, i) => ({
    id: `${REMOTE}${l.id}`,
    name: names[i],
    items: l.items,
  }));
  const places = Playlists.mirror(
    idsOf(playlists()),
    idsOf(copies),
    keepOthers,
  );
  playlists.set(picked(playlists(), places, copies));
  write();
}

/** Keeps the user's lists in [ids] order, after Favorites and Watch later
 * (`arrangePlaylists`); a list missing from [ids] stays at the end, one
 * gone is dropped. */
export function arrangeLists(ids: string[]): void {
  const places = Playlists.arranged(idsOf(playlists()), ids, 2);
  playlists.set(picked(playlists(), places));
  write();
}

/** Keeps the videos of list [id] in [order] (`arrangeVideos`); a video
 * missing from [order] stays at the end, one gone is dropped. */
export function arrangeVideos(id: string, order: VideoSummary[]): void {
  change(id, l =>
    picked(l.items, Playlists.arranged(idsOf(l.items), idsOf(order), 0)),
  );
  const kept = playlists().find(l => l.id === id);
  if (kept) followOrder(id, () => kept.items);
}
