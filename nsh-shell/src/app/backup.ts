// Export settings and Import settings (lib/app/settings_actions.dart
// `exportBackup`, `importBackup`): the settings, followed channels and
// playlists in one file in the download folder, without watch history.
// A backup is merged with what is here, so nothing on this device is lost.
import {Picker, Storage} from 'nsh';
import {Application} from 'nsh/desktop';
import {LocalFiles} from 'lumtub-native';
import {tr} from './l10n';
import {SETTINGS_KEYS} from './local-data';

/** The largest file taken as a backup. */
const MAX_FILE = 20 << 20;
/** The keys kept whole; followed channels and playlists are merged. */
const KEPT = [
  ...SETTINGS_KEYS,
  'channelPlayback',
  'channelSorts',
  'exploreZones',
];
const FOLLOWS = 'follows';
const PLAYLISTS = 'playlists';

interface Backup {
  app: 'Lumtub';
  storage: Record<string, string>;
}

interface Listed {
  id: string;
  items?: {id: string}[];
}

/** Saves the backup and says where, or why not. */
export async function exportBackup(): Promise<string> {
  const storage: Record<string, string> = {};
  for (const key of [...KEPT, FOLLOWS, PLAYLISTS]) {
    const value = await Storage.getItem(key).catch(() => null);
    if (value != null) storage[key] = value;
  }
  const backup: Backup = {app: 'Lumtub', storage};
  try {
    return `${tr('Backup saved')}\n${await LocalFiles.saveBackup(JSON.stringify(backup))}`;
  } catch (error) {
    return tr('Export failed: {0}', String(error));
  }
}

/** [mine] with the entries of [theirs] whose ids it lacks, each list's
 * items merged the same way. */
function merged(mine: Listed[], theirs: Listed[]): Listed[] {
  const known = new Map(mine.map(l => [l.id, l]));
  const lists = mine.map(l => {
    const other = theirs.find(t => t.id === l.id);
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

/** Asks for a backup and brings it in; Lumtub then starts again with it.
 * What went wrong, or none when the pick was cancelled. */
export async function importBackup(): Promise<string | null> {
  let picked;
  try {
    picked = await Picker.pickFiles({
      filters: [{name: 'Lumtub', extensions: ['json']}],
      maxSize: MAX_FILE,
    });
  } catch (error) {
    return tr("Couldn't read file: {0}", String(error));
  }
  const file = picked[0];
  if (!file) return null;
  if (!file.file) return tr("This isn't a backup exported by Lumtub");
  let backup: Partial<Backup>;
  try {
    backup = JSON.parse(await file.file.text()) as Partial<Backup>;
  } catch {
    return tr("This isn't a backup exported by Lumtub");
  }
  const storage = backup.storage;
  if (
    backup.app !== 'Lumtub' ||
    typeof storage !== 'object' ||
    storage === null
  )
    return tr("This isn't a backup exported by Lumtub");
  for (const key of KEPT) {
    if (typeof storage[key] === 'string')
      await Storage.setItem(key, storage[key]);
  }
  for (const key of [FOLLOWS, PLAYLISTS]) {
    if (typeof storage[key] !== 'string') continue;
    const mine = list(await Storage.getItem(key).catch(() => null));
    await Storage.setItem(
      key,
      JSON.stringify(merged(mine, list(storage[key]))),
    );
  }
  Application.restart();
  return tr('Settings imported');
}
