// The subscription groups on this device, as the Flutter app keeps them
// (lib/library_store.dart `ChannelGroup`, lib/app/library_controller.dart):
// a name and the followed channels in it, in the order they were made or
// arranged. Kept as `[{name, channels}]`.
import {signal, Storage} from 'nsh';
import {type Group, Groups, Playlists} from 'lumtub-native';
import {keep} from './keep';

export type {Group};

const KEY = 'groups';

export const groups = signal<Group[]>([]);

function write(): void {
  void keep(KEY, Groups.encode(groups()));
}

/** Reads the kept groups. */
export async function startGroups(): Promise<void> {
  const raw = await Storage.getItem(KEY).catch(() => null);
  groups.set(Groups.parse(raw ?? ''));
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
  const group = Groups.create(name, channels, groups().length);
  if (!group) return undefined;
  change(all => [...all, group]);
  return group;
}

export function renameGroup(id: number, name: string): void {
  const kept = Groups.name(name);
  if (!kept) return;
  change(all => all.map(g => (g.id === id ? {...g, name: kept} : g)));
}

export function removeGroup(id: number): void {
  change(all => all.filter(g => g.id !== id));
}

/** Keeps the groups in [ids] order, which names the same groups
 * (`arrangeGroups`); one missing stays at the end. */
export function arrangeGroups(ids: number[]): void {
  change(all =>
    Playlists.arranged(
      all.map(g => String(g.id)),
      ids.map(String),
      0,
    ).map(at => all[at]),
  );
}

/** Puts [channel] in group [id] or takes it out. */
export function setInGroup(
  id: number,
  channel: string,
  inGroup: boolean,
): void {
  change(all =>
    all.map(g => {
      if (g.id !== id) return g;
      const channels = Groups.setIn(g.channels, channel, inGroup);
      return channels ? {...g, channels} : g;
    }),
  );
}

/** Takes the channels [ids], no longer followed, out of every group. */
export function leaveGroups(ids: string[]): void {
  const left = Groups.leave(groups(), ids);
  if (left) change(() => left);
}
