// Export settings and Import settings (lib/app/settings_actions.dart
// `exportBackup`, `importBackup`): a zip in the download folder with the
// settings, the followed channels and the videos of the playlists, and
// everything learnt, without watch history. The Rust side (`BackupZip`) reads
// and merges a picked file, so nothing on this device is lost.
import {touchFirst} from './form';
import {saveExport} from './save-export';
import {Picker, Storage} from 'nsh';
import {FileDialog} from 'nsh/desktop';
import {BackupZip} from 'lumtub-native';
import {tr, trFileMessage} from './l10n';
import {SETTINGS_KEYS, takeUpStored} from './local-data';

/** The largest file taken as a backup. */
const MAX_FILE = 512 << 20;
/** How long the message stays before Lumtub starts again. */
const RESTART_AFTER_MS = 3000;
/** The keys kept whole; followed channels, playlists and groups are merged. */
const KEPT = [...SETTINGS_KEYS, 'channelPlayback'];
const FOLLOWS = 'follows';
const PLAYLISTS = 'playlists';
const GROUPS = 'groups';
const MERGED = [FOLLOWS, PLAYLISTS, GROUPS];

/** Saves the backup and says where, or why not. */
export async function exportBackup(): Promise<string> {
  const storage: Record<string, string> = {};
  await read([...KEPT, ...MERGED], storage);
  const document = {
    app: 'Lumtub',
    version: 2,
    exported: new Date().toISOString(),
    storage,
  };
  try {
    const path = await saveExport(
      await BackupZip.export(JSON.stringify(document)),
    );
    return path ? `${tr('Backup saved')}\n${path}` : '';
  } catch (error) {
    return tr('Export failed: {0}', trFileMessage(error));
  }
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
  // A desktop's dialog names the file, which is then read where it lies; a
  // phone's picker hands over its bytes only.
  const path = touchFirst
    ? undefined
    : await FileDialog.openFile({
        filters: [{name: 'Lumtub', extensions: ['zip', 'json']}],
      }).catch(() => undefined);
  if (path === null) return null;
  let bytes: File | undefined;
  if (path === undefined) {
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
    bytes = file.file;
  }
  const here: Record<string, string> = {};
  await read(MERGED, here);
  let got;
  try {
    got = bytes
      ? await BackupZip.import(
          new Uint8Array(await bytes.arrayBuffer()),
          JSON.stringify(here),
          KEPT,
          tr('Playlist'),
        )
      : await BackupZip.importFile(
          path ?? '',
          JSON.stringify(here),
          KEPT,
          tr('Playlist'),
        );
  } catch {
    return tr("This isn't a backup exported by Lumtub");
  }
  for (const {key, value} of got.writes) await Storage.setItem(key, value);
  // Lumtub starts again with what was brought in, after the message shows.
  await takeUpStored(RESTART_AFTER_MS);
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
