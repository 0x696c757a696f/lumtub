// Sync across devices (lib/learning/learning_sync.dart): makes the syncs the
// Rust side says are due while sync is on, and reads again what one changed.
import {cleanup, effect, lifecycle, signal} from 'nsh';
import {Application, currentWindow} from 'nsh/desktop';
import {LearningSync, Playback} from 'lumtub-native';

import {readAppearance} from './appearance';
import {startChannelSorts} from './channel-sorts';
import {startExploreFilters} from './explore-filters';
import {startExploreZones} from './explore-zones';
import {readFilters} from './filters';
import {fillPictures, startFollows} from './follows';
import {startGroups} from './groups';
import {startLanguage} from './l10n';
import {refreshLearning} from './learning';
import {readLooks} from './looks';
import {startPlaylists} from './playlists';
import {startPreferences} from './preferences';
import {comeBackPages, openSignIn} from './sign-in';
import {installOnQuit, installsOnQuit} from './updates';

/** What reads each storage entry a sync may change; `learning` stands for
 * what was learnt, which the Rust side keeps. */
const READERS: Record<string, () => unknown> = {
  follows: () => startFollows().then(fillPictures),
  playlists: startPlaylists,
  groups: startGroups,
  preferences: startPreferences,
  filters: readFilters,
  looks: readLooks,
  skin: readAppearance,
  warmLight: readAppearance,
  themeMode: readAppearance,
  accent: readAppearance,
  language: startLanguage,
  exploreZones: startExploreZones,
  exploreFilters: startExploreFilters,
  channelSorts: startChannelSorts,
  learning: refreshLearning,
};

function read(keys: string[]): void {
  for (const reader of new Set(keys.map(key => READERS[key]))) void reader?.();
}

/** The longest a quit waits for the sync, in ms. */
const QUIT_WAIT = 5000;

/** Sync is on: a closing window waits for [quit]. */
export const syncing = signal(false);
let following = false;

/** Makes the syncs that are due for as long as sync is on. */
async function follow(): Promise<void> {
  if (following) return;
  following = true;
  syncing.set(LearningSync.view().on);
  while (LearningSync.view().on) read(await LearningSync.next());
  following = false;
  syncing.set(false);
}

/** Keeps this device in step from now on. */
export function startSync(): void {
  void follow();
  // What was changed last goes out before the system may stop the app.
  effect(() => {
    // Also writes the last grade, sync or no sync.
    if (lifecycle() === 'background') LearningSync.flush();
  });
  effect(() => {
    // The user's quit key and menu, which quit by themselves otherwise.
    if (syncing() || installsOnQuit())
      cleanup(Application.on('quitRequest', () => void quit()));
  });
}

/** Quits Lumtub, once what changed since the last sync was sent, out of
 * sight and for [QUIT_WAIT] at most (`_flushSync`), and a downloaded update's
 * installer has started. */
export async function quit(win = currentWindow()): Promise<void> {
  Playback.hush();
  const unsent = syncing() && (await LearningSync.unsent());
  if (unsent || installsOnQuit()) win?.hide();
  if (unsent) {
    await Promise.race([
      LearningSync.syncNow(),
      new Promise(done => setTimeout(done, QUIT_WAIT)),
    ]);
  }
  await installOnQuit();
  Application.quit();
}

/** Sets sync up with a WebDAV folder, as `LearningSync.connect`. */
export async function connectSync(
  ...folder: Parameters<typeof LearningSync.connect>
): Promise<void> {
  read(await LearningSync.connect(...folder));
  void follow();
}

/** Sets sync up in a folder of the app's own at the service [kind], signed
 * in to on its page. */
export async function connectCloud(
  kind: string,
  password: string,
): Promise<void> {
  void openSignIn(LearningSync.signInPage(kind), LearningSync.cancelSignIn);
  read(await LearningSync.connectCloud(password, comeBackPages()));
  void follow();
}

export async function syncNow(): Promise<void> {
  read(await LearningSync.syncNow());
}
