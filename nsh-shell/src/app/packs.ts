// Data packs (lib/packs.dart `PackManager`): models, language data and
// shaders downloaded only when wanted, kept by the Rust side from a signed
// catalog. The page reads the list again while a download or a check runs.
import {signal} from 'nsh';
import {type PackInfo, type PackList, Packs} from 'lumtub-native';
import {language, tr, trMessage} from './l10n';
import {say} from './say';

/** How often the list is read while something runs. */
const FOLLOW_MS = 500;

export const packList = signal<PackList>(Packs.state(language()));

let following: ReturnType<typeof setInterval> | undefined;

/** Reads the list again, in the language shown. */
export function readPacks(): void {
  packList.set(Packs.state(language()));
}

function follow(): void {
  if (following) return;
  following = setInterval(() => {
    readPacks();
    if (packList().busy || packList().refreshing) return;
    clearInterval(following);
    following = undefined;
  }, FOLLOW_MS);
}

/** The kind of a pack in words (`PackKind.label`). */
export function kindLabel(kind: string): string {
  switch (kind) {
    case 'runtime':
      return tr('Runtime');
    case 'model':
      return tr('AI model');
    case 'shader':
      return tr('Shaders');
    default:
      return tr('Language data');
  }
}

/** Downloads the catalog of what can be installed. */
export async function refreshPacks(): Promise<void> {
  const done = Packs.refresh();
  readPacks();
  follow();
  await done;
  readPacks();
}

/** Downloads [pack], saying why when it fails. */
export async function installPack(pack: PackInfo): Promise<void> {
  const done = Packs.install(pack.id);
  readPacks();
  follow();
  try {
    await done;
  } catch (e) {
    say(tr('Could not download {0}: {1}', pack.title, trMessage(e)));
  }
  readPacks();
}

/** Deletes [pack] from this device. */
export async function removePack(pack: PackInfo): Promise<void> {
  await Packs.remove(pack.id);
  readPacks();
}
