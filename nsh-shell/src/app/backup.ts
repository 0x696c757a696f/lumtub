// Export settings and Import settings (lib/app/settings_actions.dart
// `exportBackup`, `importBackup`): a zip in the download folder with the
// settings, the followed channels and the videos of the playlists, and
// everything learnt (the Rust side, `BackupZip`), without watch history.
// A backup is merged with what is here, so nothing on this device is lost.
import {Picker, Storage} from 'nsh';
import {Application} from 'nsh/desktop';
import {BackupZip} from 'lumtub-native';
import {tr, trFileMessage} from './l10n';
import {SETTINGS_KEYS} from './local-data';

/** The largest file taken as a backup. */
const MAX_FILE = 512 << 20;
/** How long the message stays before Lumtub starts again. */
const RESTART_AFTER_MS = 3000;
/** The keys kept whole; followed channels and playlists are merged. */
const KEPT = [
  ...SETTINGS_KEYS,
  'channelPlayback',
  'channelSorts',
  'exploreZones',
];
const FOLLOWS = 'follows';
const PLAYLISTS = 'playlists';

interface Listed {
  id: string;
  items?: {id: string}[];
}

/** What a backup added: channels, videos and playlists. */
interface Added {
  channels: number;
  videos: number;
  playlists: number;
}

/** The followed channels, the videos and the lists as the Flutter app's
 * backup holds its `library`, so either app finds them
 * (`LibraryBackup.toJson`). */
function libraryOf(storage: Record<string, string>) {
  const video = (v: Record<string, unknown>) => ({
    id: v.id,
    title: v.title,
    channel: v.channel,
    duration: v.seconds ?? null,
    url: `https://www.youtube.com/watch?v=${String(v.id)}`,
    ...(v.views != null ? {view_count: v.views} : {}),
    ...(v.channelId ? {channel_id: v.channelId} : {}),
  });
  const items = (id: string) =>
    (list(storage[PLAYLISTS]).find(l => l.id === id)?.items ?? []).map(v =>
      video(v as Record<string, unknown>),
    );
  const channels = list(storage[FOLLOWS]) as unknown as {
    id: string;
    name: string;
    avatar?: string;
  }[];
  return {
    channels: channels.map(c => ({
      id: c.id,
      name: c.name,
      ...(c.avatar ? {avatar: c.avatar} : {}),
    })),
    favorites: items('favorites'),
    watchLater: items('watch-later'),
    playlists: list(storage[PLAYLISTS])
      .filter(
        l =>
          l.id !== 'favorites' &&
          l.id !== 'watch-later' &&
          !l.id.startsWith('yt:'),
      )
      .map(l => ({
        id: l.id,
        name: (l as unknown as {name?: string}).name ?? '',
        items: items(l.id),
      })),
  };
}

/** Saves the backup and says where, or why not. */
export async function exportBackup(): Promise<string> {
  const storage: Record<string, string> = {};
  for (const key of [...KEPT, FOLLOWS, PLAYLISTS]) {
    const value = await Storage.getItem(key).catch(() => null);
    if (value != null) storage[key] = value;
  }
  const document = {
    app: 'Lumtub',
    version: 2,
    exported: new Date().toISOString(),
    storage,
    library: libraryOf(storage),
  };
  try {
    return `${tr('Backup saved')}\n${await BackupZip.export(JSON.stringify(document))}`;
  } catch (error) {
    return tr('Export failed: {0}', trFileMessage(error));
  }
}

/** [mine] with the entries of [theirs] whose ids it lacks, each list's
 * items merged the same way. */
function merged(mine: Listed[], theirs: Listed[]): Listed[] {
  const known = new Set(mine.map(l => l.id));
  const others = new Map(theirs.map(t => [t.id, t]));
  const lists = mine.map(l => {
    const other = others.get(l.id);
    if (!other?.items || !l.items) return l;
    const have = new Set(l.items.map(v => v.id));
    return {
      ...l,
      items: [...l.items, ...other.items.filter(v => !have.has(v.id))],
    };
  });
  return [...lists, ...theirs.filter(t => !known.has(t.id))];
}

function list(text: string | null | undefined): Listed[] {
  try {
    const parsed: unknown = JSON.parse(text ?? '[]');
    return Array.isArray(parsed)
      ? parsed.filter((l): l is Listed => typeof (l as Listed)?.id === 'string')
      : [];
  } catch {
    return [];
  }
}

/** What [theirs] adds to [mine]: the lists new to it, and the videos of the
 * others it lacks. */
function additions(
  mine: Listed[],
  theirs: Listed[],
): {lists: number; videos: number} {
  const known = new Map(
    mine.map(l => [l.id, new Set(l.items?.map(v => v.id))]),
  );
  let videos = 0;
  let lists = 0;
  for (const l of theirs) {
    const have = known.get(l.id);
    if (!have) lists++;
    for (const v of l.items ?? []) if (!have?.has(v.id)) videos++;
  }
  return {lists, videos};
}

/** A Flutter backup's `library` as the lists and channels kept here. */
function storageOfLibrary(
  library: Record<string, unknown>,
): Record<string, string> {
  const array = (value: unknown): Record<string, unknown>[] =>
    Array.isArray(value) ? (value as Record<string, unknown>[]) : [];
  const video = (v: Record<string, unknown>) =>
    typeof v.id === 'string'
      ? [
          {
            id: v.id,
            kind: 'video',
            title: String(v.title ?? ''),
            channel: String(v.channel ?? ''),
            channelId: String(v.channel_id ?? ''),
            seconds: typeof v.duration === 'number' ? v.duration : undefined,
            views: typeof v.view_count === 'number' ? v.view_count : undefined,
            live: false,
            members: false,
            length: '',
            count: '',
            thumbnail: `https://i.ytimg.com/vi/${v.id}/mqdefault.jpg`,
          },
        ]
      : [];
  const named = (id: string, name: string, from: unknown) => ({
    id,
    name,
    items: array(from).flatMap(video),
  });
  return {
    [FOLLOWS]: JSON.stringify(
      array(library.channels)
        .filter(c => typeof c.id === 'string')
        .map(c => ({
          id: c.id,
          name: String(c.name ?? ''),
          avatar: String(c.avatar ?? ''),
          subscribers: '',
        })),
    ),
    [PLAYLISTS]: JSON.stringify([
      named('favorites', '', library.favorites),
      named('watch-later', '', library.watchLater),
      ...array(library.playlists)
        .filter(l => typeof l.id === 'string')
        .map(l => named(String(l.id), String(l.name ?? ''), l.items)),
    ]),
  };
}

/** Asks for a backup and brings it in; Lumtub then starts again with it.
 * What went wrong or what was added, or none when the pick was cancelled. */
export async function importBackup(): Promise<string | null> {
  let picked;
  try {
    picked = await Picker.pickFiles({
      filters: [{name: 'Lumtub', extensions: ['zip', 'json']}],
      maxSize: MAX_FILE,
    });
  } catch (error) {
    return tr("Couldn't read file: {0}", trFileMessage(error));
  }
  const file = picked[0];
  if (!file) return null;
  if (!file.file) return tr("This isn't a backup exported by Lumtub");
  const bytes = new Uint8Array(await file.file.arrayBuffer());
  let learnt = 0;
  let text: string;
  if (bytes[0] === 0x50 && bytes[1] === 0x4b) {
    try {
      const got = await BackupZip.import(bytes);
      learnt = got.learnt;
      text = got.settings;
    } catch {
      return tr("This isn't a backup exported by Lumtub");
    }
  } else {
    text = new TextDecoder().decode(bytes);
  }
  let backup: {app?: unknown; storage?: unknown; library?: unknown};
  try {
    backup = text ? (JSON.parse(text) as typeof backup) : {};
  } catch {
    return tr("This isn't a backup exported by Lumtub");
  }
  if (text && backup.app !== 'Lumtub' && backup.app !== 'YTPlus')
    return tr("This isn't a backup exported by Lumtub");
  const storage: Record<string, unknown> =
    typeof backup.storage === 'object' && backup.storage !== null
      ? (backup.storage as Record<string, unknown>)
      : typeof backup.library === 'object' && backup.library !== null
        ? storageOfLibrary(backup.library as Record<string, unknown>)
        : {};
  if (!text && learnt === 0)
    return tr("This isn't a backup exported by Lumtub");
  const added: Added = {channels: 0, videos: 0, playlists: 0};
  for (const key of KEPT) {
    if (typeof storage[key] === 'string')
      await Storage.setItem(key, storage[key]);
  }
  for (const key of [FOLLOWS, PLAYLISTS]) {
    if (typeof storage[key] !== 'string') continue;
    const mine = list(await Storage.getItem(key).catch(() => null));
    const theirs = list(storage[key]);
    if (key === FOLLOWS) {
      const have = new Set(mine.map(c => c.id));
      added.channels = theirs.filter(c => !have.has(c.id)).length;
    } else {
      const more = additions(mine, theirs);
      added.videos = more.videos;
      added.playlists = more.lists;
    }
    await Storage.setItem(key, JSON.stringify(merged(mine, theirs)));
  }
  // Lumtub starts again with what was brought in, after the message shows.
  setTimeout(() => Application.restart(), RESTART_AFTER_MS);
  return added.channels + added.videos + added.playlists + learnt > 0
    ? tr(
        'Backup imported; added {0} channels, {1} videos, {2} playlists and {3} learning entries',
        added.channels,
        added.videos,
        added.playlists,
        learnt,
      )
    : tr('Settings imported');
}
