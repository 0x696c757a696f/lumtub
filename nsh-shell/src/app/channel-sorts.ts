// The order last picked on each channel, kept for the next time it opens
// (lib/app_preferences.dart `channelSorts`): the newest MAX_KEPT channels,
// newest first being left out as the default.
import {Storage} from 'nsh';
import {keep} from './keep';

const KEY = 'channelSorts';
/** The most channels kept, the oldest picked dropped first
 * (`AppPreferences.channelSortsKept`). */
const MAX_KEPT = 500;

/** Channel id to the order picked, oldest picked first. */
const kept = new Map<string, string>();

/** Reads the kept orders; entries of the wrong shape are dropped. */
export async function startChannelSorts(): Promise<void> {
  const raw = await Storage.getItem(KEY).catch(() => null);
  kept.clear();
  try {
    const saved = (raw ? JSON.parse(raw) : {}) as Record<string, unknown>;
    for (const [id, sort] of Object.entries(saved).slice(-MAX_KEPT)) {
      if (typeof sort === 'string') kept.set(id, sort);
    }
  } catch {
    kept.clear();
  }
}

/** The order last picked on channel [id], if any. */
export function channelSort(id: string): string | undefined {
  return kept.get(id);
}

/** Keeps [sort] as channel [id]'s order; [latest] forgets it. */
export function keepChannelSort(
  id: string,
  sort: string,
  latest: string,
): void {
  kept.delete(id);
  if (sort !== latest) kept.set(id, sort);
  while (kept.size > MAX_KEPT) kept.delete(kept.keys().next().value as string);
  void keep(KEY, JSON.stringify(Object.fromEntries(kept)));
}
