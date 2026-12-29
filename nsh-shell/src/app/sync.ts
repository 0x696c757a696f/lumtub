// Sync across devices (lib/learning/learning_sync.dart): makes the syncs the
// Rust side says are due while sync is on, and reads again what one changed.
import {effect, lifecycle} from 'nsh';
import {LearningSync} from 'lumtub-native';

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

let following = false;

/** Makes the syncs that are due for as long as sync is on. */
async function follow(): Promise<void> {
  if (following) return;
  following = true;
  while (LearningSync.view().on) read(await LearningSync.next());
  following = false;
}

/** Keeps this device in step from now on. */
export function startSync(): void {
  void follow();
  // What was changed last goes out before the system may stop the app.
  effect(() => {
    if (lifecycle() === 'background' && LearningSync.view().on)
      LearningSync.flush();
  });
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
