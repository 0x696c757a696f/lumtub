// What keeps videos out of lists, kept as the Flutter app keeps it
// (lib/app_preferences.dart): blocked channels, title keywords, Shorts and a
// shortest length. The rules are applied on the Rust side (Filters.set), to
// each list read after a change.
import { signal, Storage } from "nsh";
import { Filters } from "lumtub-native";

/** The most channels blocked and keywords kept. */
export const MAX_ITEMS = 5000;
/** The longest keyword, in characters. */
export const MAX_KEYWORD = 200;
/** The shortest lengths offered, in minutes (`_durations`). */
export const MIN_LENGTHS = [0, 1, 3, 5, 10, 20];
const KEY = "filters";

export interface BlockedChannel {
  id: string;
  name: string;
}

export const blockedChannels = signal<BlockedChannel[]>([]);
export const blockedKeywords = signal<string[]>([]);
export const hideShorts = signal(false);
/** Videos shorter than this many minutes are hidden; 0 for none. */
export const minLength = signal(0);
/** Videos watched to the end are left out of lists (by this device's
 * playback progress, so on this side rather than the Rust one). */
export const hideWatched = signal(false);
/** The Subscriptions feed goes through the rules too; blocked channels are
 * left out of it either way. */
export const filterFollowed = signal(true);

interface Kept {
  blockedChannels?: unknown;
  blockedKeywords?: unknown;
  hideShorts?: unknown;
  minDurationMinutes?: unknown;
  hideWatched?: unknown;
  filterSubscriptions?: unknown;
}

/** Hands the rules to the Rust side and keeps them. */
function apply(write = true): void {
  const channels = blockedChannels();
  Filters.set(
    channels.map((c) => c.id),
    channels.map((c) => c.name),
    blockedKeywords(),
    hideShorts(),
    minLength(),
    filterFollowed(),
  );
  if (!write) return;
  const kept: Kept = {
    blockedChannels: channels,
    blockedKeywords: blockedKeywords(),
    hideShorts: hideShorts(),
    minDurationMinutes: minLength(),
    hideWatched: hideWatched(),
    filterSubscriptions: filterFollowed(),
  };
  void Storage.setItem(KEY, JSON.stringify(kept));
}

/** Reads the kept rules; values of the wrong kind are left at their default. */
export async function startFilters(): Promise<void> {
  const raw = await Storage.getItem(KEY).catch(() => null);
  let kept: Kept = {};
  try {
    kept = raw ? (JSON.parse(raw) as Kept) : {};
  } catch {
    kept = {};
  }
  if (Array.isArray(kept.blockedChannels)) {
    blockedChannels.set(
      kept.blockedChannels
        .filter((c): c is BlockedChannel => typeof c?.id === "string" && typeof c.name === "string")
        .slice(0, MAX_ITEMS),
    );
  }
  if (Array.isArray(kept.blockedKeywords)) {
    blockedKeywords.set(kept.blockedKeywords.filter((k): k is string => typeof k === "string" && k.length <= MAX_KEYWORD).slice(0, MAX_ITEMS));
  }
  if (typeof kept.hideShorts === "boolean") hideShorts.set(kept.hideShorts);
  if (typeof kept.minDurationMinutes === "number" && MIN_LENGTHS.includes(kept.minDurationMinutes)) minLength.set(kept.minDurationMinutes);
  if (typeof kept.hideWatched === "boolean") hideWatched.set(kept.hideWatched);
  if (typeof kept.filterSubscriptions === "boolean") filterFollowed.set(kept.filterSubscriptions);
  apply(false);
}

export function isBlocked(id: string): boolean {
  return blockedChannels().some((c) => c.id === id);
}

/** Blocks the channel [id] called [name]; false without an id. */
export function block(id: string, name: string): boolean {
  if (!id) return false;
  const rest = blockedChannels().filter((c) => c.id !== id);
  blockedChannels.set([{ id, name: name.slice(0, MAX_KEYWORD) }, ...rest].slice(0, MAX_ITEMS));
  apply();
  return true;
}

export function unblock(id: string): void {
  blockedChannels.set(blockedChannels().filter((c) => c.id !== id));
  apply();
}

/** Adds keyword [word]; false when it is empty, too long or there already. */
export function addKeyword(word: string): boolean {
  const kept = word.trim();
  const lower = kept.toLowerCase();
  if (!kept || kept.length > MAX_KEYWORD || blockedKeywords().some((k) => k.toLowerCase() === lower)) return false;
  blockedKeywords.set([...blockedKeywords(), kept].slice(0, MAX_ITEMS));
  apply();
  return true;
}

export function removeKeyword(word: string): void {
  blockedKeywords.set(blockedKeywords().filter((k) => k !== word));
  apply();
}

export function useHideShorts(on: boolean): void {
  hideShorts.set(on);
  apply();
}

export function useMinLength(minutes: number): void {
  if (!MIN_LENGTHS.includes(minutes)) return;
  minLength.set(minutes);
  apply();
}

export function useHideWatched(on: boolean): void {
  hideWatched.set(on);
  apply();
}

export function useFilterFollowed(on: boolean): void {
  filterFollowed.set(on);
  apply();
}
