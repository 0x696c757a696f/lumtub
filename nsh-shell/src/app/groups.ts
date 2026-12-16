// The subscription groups on this device, as the Flutter app keeps them
// (lib/library_store.dart `ChannelGroup`, lib/app/library_controller.dart):
// a name and the followed channels in it, in the order they were made or
// arranged. Kept as `[{name, channels}]`.
import {signal, Storage} from 'nsh';

const KEY = 'groups';
/** The most groups kept, and the longest name, in characters. */
const MAX_GROUPS = 200;
const MAX_NAME = 100;

/** A group; [id] only tells it apart while the app runs. */
export interface Group {
  id: number;
  name: string;
  channels: string[];
}

export const groups = signal<Group[]>([]);
let counter = 0;

function write(): void {
  void Storage.setItem(
    KEY,
    JSON.stringify(groups().map(({name, channels}) => ({name, channels}))),
  );
}

/** Reads the kept groups; entries of the wrong shape are dropped. */
export async function startGroups(): Promise<void> {
  const raw = await Storage.getItem(KEY).catch(() => null);
  try {
    const kept: unknown = raw ? JSON.parse(raw) : [];
    if (!Array.isArray(kept)) return;
    groups.set(
      kept
        .filter(
          (g): g is {name: string; channels: unknown[]} =>
            typeof g?.name === 'string' &&
            g.name.trim() !== '' &&
            Array.isArray(g.channels),
        )
        .slice(0, MAX_GROUPS)
        .map(g => ({
          id: counter++,
          name: g.name.trim().slice(0, MAX_NAME),
          channels: [
            ...new Set(g.channels.filter(c => typeof c === 'string')),
          ] as string[],
        })),
    );
  } catch {
    groups.set([]);
  }
}

function change(update: (all: Group[]) => Group[]): void {
  groups.set(update(groups()));
  write();
}

/** A new group named [name] with [channels] in it; none when the name is
 * empty or there are as many groups as are kept. */
export function addGroup(
  name: string,
  channels: string[] = [],
): Group | undefined {
  const trimmed = name.trim().slice(0, MAX_NAME);
  if (!trimmed || groups().length >= MAX_GROUPS) return undefined;
  const group = {id: counter++, name: trimmed, channels};
  change(all => [...all, group]);
  return group;
}

export function renameGroup(id: number, name: string): void {
  const trimmed = name.trim().slice(0, MAX_NAME);
  if (!trimmed) return;
  change(all => all.map(g => (g.id === id ? {...g, name: trimmed} : g)));
}

export function removeGroup(id: number): void {
  change(all => all.filter(g => g.id !== id));
}

/** Keeps the groups in [ids] order, which names the same groups
 * (`arrangeGroups`); one missing stays at the end. */
export function arrangeGroups(ids: number[]): void {
  change(all => [
    ...ids.flatMap(id => all.filter(g => g.id === id)),
    ...all.filter(g => !ids.includes(g.id)),
  ]);
}

/** Puts [channel] in group [id] or takes it out. */
export function setInGroup(
  id: number,
  channel: string,
  inGroup: boolean,
): void {
  change(all =>
    all.map(g =>
      g.id !== id || g.channels.includes(channel) === inGroup
        ? g
        : {
            ...g,
            channels: inGroup
              ? [...g.channels, channel]
              : g.channels.filter(c => c !== channel),
          },
    ),
  );
}

/** Takes the channels [ids], no longer followed, out of every group. */
export function leaveGroups(ids: string[]): void {
  if (!groups().some(g => g.channels.some(c => ids.includes(c)))) return;
  change(all =>
    all.map(g => ({...g, channels: g.channels.filter(c => !ids.includes(c))})),
  );
}
