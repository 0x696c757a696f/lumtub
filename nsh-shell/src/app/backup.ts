// Export settings and Import settings (lib/app/settings_actions.dart
// `exportBackup`, `importBackup`): a zip in the download folder with the
// settings, the followed channels and the videos of the playlists, and
// everything learnt, without watch history. The Rust side (`BackupZip`) reads
// and merges a picked file, so nothing on this device is lost.
import {Picker, Storage} from 'nsh';
import {Application} from 'nsh/desktop';
import {BackupZip} from 'lumtub-native';
import {tr, trFileMessage} from './l10n';
import {SETTINGS_KEYS} from './local-data';

/** The largest file taken as a backup. */
const MAX_FILE = 512 << 20;
/** How long the message stays before Lumtub starts again. */
const RESTART_AFTER_MS = 3000;
/** The keys kept whole; followed channels, playlists and groups are merged. */
const KEPT = [
  ...SETTINGS_KEYS,
  'channelPlayback',
  'channelSorts',
  'exploreZones',
];
const FOLLOWS = 'follows';
const PLAYLISTS = 'playlists';
const GROUPS = 'groups';
const MERGED = [FOLLOWS, PLAYLISTS, GROUPS];

interface Listed {
  id: string;
  items?: {id: string}[];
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
    groups: array(storage[GROUPS]),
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
  await read([...KEPT, ...MERGED], storage);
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

function array(text: string | undefined): unknown[] {
  try {
    const parsed: unknown = JSON.parse(text ?? '[]');
    return Array.isArray(parsed) ? parsed : [];
  } catch {
    return [];
  }
}

function list(text: string | undefined): Listed[] {
  return array(text).filter(
    (l): l is Listed => typeof (l as Listed)?.id === 'string',
  );
}

async function read(
  keys: string[],
  into: Record<string, string>,
): Promise<void> {
  for (const key of keys) {
    const value = await Storage.getItem(key).catch(() => null);
    if (value != null) into[key] = value;
  }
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
  const here: Record<string, string> = {};
  await read(MERGED, here);
  let got;
  try {
    got = await BackupZip.import(
      new Uint8Array(await file.file.arrayBuffer()),
      JSON.stringify(here),
      KEPT,
      tr('Playlist'),
    );
  } catch {
    return tr("This isn't a backup exported by Lumtub");
  }
  for (const {key, value} of got.writes) await Storage.setItem(key, value);
  // Lumtub starts again with what was brought in, after the message shows.
  setTimeout(() => Application.restart(), RESTART_AFTER_MS);
  const {channels, videos, playlists, learnt} = got;
  return channels + videos + playlists + learnt > 0
    ? tr(
        'Backup imported; added {0} channels, {1} videos, {2} playlists and {3} learning entries',
        channels,
        videos,
        playlists,
        learnt,
      )
    : tr('Settings imported');
}
