// Channels followed on this device, as the Flutter app keeps them without
// a Google account (lib/library_store.dart `followed`): newest first, each
// once, at most MAX_FOLLOWS.
import { signal, Storage } from "nsh";
import type { ChannelSummary } from "lumtub-native";

/** The most channels kept; the Subscriptions feed reads this many. */
export const MAX_FOLLOWS = 500;
const KEY = "follows";

export const follows = signal<ChannelSummary[]>([]);

function valid(entry: unknown): entry is ChannelSummary {
  const e = entry as ChannelSummary;
  return typeof e?.id === "string" && typeof e.name === "string";
}

function write(): void {
  void Storage.setItem(KEY, JSON.stringify(follows()));
}

/** Reads the kept channels; entries of the wrong shape are dropped. */
export async function startFollows(): Promise<void> {
  const raw = await Storage.getItem(KEY).catch(() => null);
  try {
    const kept: unknown = raw ? JSON.parse(raw) : [];
    if (Array.isArray(kept)) follows.set(kept.filter(valid).slice(0, MAX_FOLLOWS));
  } catch {
    follows.set([]);
  }
}

export function isFollowing(id: string): boolean {
  return follows().some((c) => c.id === id);
}

export function follow(channel: ChannelSummary): void {
  const rest = follows().filter((c) => c.id !== channel.id);
  follows.set([{ ...channel, subscribers: "" }, ...rest].slice(0, MAX_FOLLOWS));
  write();
}

export function unfollow(id: string): void {
  follows.set(follows().filter((c) => c.id !== id));
  write();
}
