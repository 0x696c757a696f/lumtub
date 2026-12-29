// Channels followed on this device, as the Flutter app keeps them without
// a Google account (lib/library_store.dart `followed`): newest first, each
// once, at most MAX_FOLLOWS.
import {signal, Storage} from 'nsh';
import {YouTube, type ChannelSummary} from 'lumtub-native';
import {leaveGroups} from './groups';
import {keep} from './keep';

/** The most channels kept. */
export const MAX_FOLLOWS = YouTube.mostFollows();
const KEY = 'follows';
/** The most channels asked for a picture after one read of the feed. */
const PICTURES = 60;

export const follows = signal<ChannelSummary[]>([]);

function valid(entry: unknown): entry is ChannelSummary {
  const e = entry as ChannelSummary;
  return typeof e?.id === 'string' && typeof e.name === 'string';
}

function write(): void {
  void keep(KEY, JSON.stringify(follows()));
}

/** Reads the kept channels; entries of the wrong shape are dropped. */
export async function startFollows(): Promise<void> {
  const raw = await Storage.getItem(KEY).catch(() => null);
  try {
    const kept: unknown = raw ? JSON.parse(raw) : [];
    if (Array.isArray(kept))
      follows.set(kept.filter(valid).slice(0, MAX_FOLLOWS));
  } catch {
    follows.set([]);
  }
}

export function isFollowing(id: string): boolean {
  return follows().some(c => c.id === id);
}

export function follow(channel: ChannelSummary): void {
  const rest = follows().filter(c => c.id !== channel.id);
  follows.set([{...channel, subscribers: ''}, ...rest].slice(0, MAX_FOLLOWS));
  write();
}

export function unfollow(id: string): void {
  follows.set(follows().filter(c => c.id !== id));
  leaveGroups([id]);
  write();
}

/** Channels asked for their picture since the app started. */
const asked = new Set<string>();

/** Looks up the pictures of the channels followed without one, each once a
 * session, and keeps them (`fillMissingAvatars`). */
export async function fillPictures(): Promise<void> {
  const ids = follows()
    .filter(c => !c.avatar && !asked.has(c.id))
    .slice(0, PICTURES)
    .map(c => c.id);
  if (ids.length === 0) return;
  for (const id of ids) asked.add(id);
  const found = new Map(
    (await YouTube.channelPictures(ids)).map(c => [c.id, c.avatar]),
  );
  if (found.size === 0) return;
  follows.set(
    follows().map(c =>
      c.avatar ? c : {...c, avatar: found.get(c.id) ?? c.avatar},
    ),
  );
  write();
}

/** Follows those of [channels] not followed yet, as the newest, as many as
 * fit, and keeps the names and pictures of the others current; how many were
 * added and how many were followed before. */
export function followAll(channels: ChannelSummary[]): {
  added: number;
  already: number;
} {
  const have = new Map(follows().map(c => [c.id, c]));
  const fresh = new Map<string, ChannelSummary>();
  let already = 0;
  let updated = false;
  for (const c of channels) {
    const known = have.get(c.id);
    if (!known) {
      if (!fresh.has(c.id)) fresh.set(c.id, {...c, subscribers: ''});
      else already += 1;
      continue;
    }
    already += 1;
    if (c.avatar && (c.avatar !== known.avatar || c.name !== known.name)) {
      have.set(c.id, {...c, subscribers: ''});
      updated = true;
    }
  }
  const room = Math.max(0, MAX_FOLLOWS - follows().length);
  const added = [...fresh.values()].slice(0, room);
  if (added.length > 0 || updated) {
    follows.set([
      ...added.reverse(),
      ...follows().map(c => have.get(c.id) ?? c),
    ]);
    write();
  }
  return {added: added.length, already};
}

/** Stops following the channels [ids]; how many were followed. */
export function unfollowAll(ids: string[]): number {
  const gone = new Set(ids);
  const before = follows().length;
  follows.set(follows().filter(c => !gone.has(c.id)));
  leaveGroups(ids);
  write();
  return before - follows().length;
}
