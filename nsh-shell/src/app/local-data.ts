// What Settings' "Clear local data" and "Reset all settings" remove
// (lib/app/settings_actions.dart `clearLocalData`, `resetSettings`).
import {Storage} from 'nsh';
import {Application} from 'nsh/desktop';
import {
  LocalFiles,
  Logs,
  Network,
  Scrobble,
  Translate,
  WatchTime,
} from 'lumtub-native';
import {confirm} from '../ui/confirm';
import {googleSignOut, webSignOut} from './account';
import {useAppIcon} from './app-icon';
import {font, readAppearance, skin, START_SKIN} from './appearance';
import {forgetChannels, startChannelPlayback} from './channel-playback';
import {startChannelSorts} from './channel-sorts';
import {forgetBrandings} from './dearrow';
import {startExploreFilters} from './explore-filters';
import {startExploreZones} from './explore-zones';
import {forgetFeed} from './feed';
import {readFilters} from './filters';
import {startFollows} from './follows';
import {touchFirst} from './form';
import {glassBlur, glassClarity, glassOn, glassWhole} from './glass';
import {startGroups} from './groups';
import {forgetForYou, KEPT_FEED} from './for-you';
import {forgetAll} from './history';
import {startLanguage, tr, trMessage} from './l10n';
import {readLooks} from './looks';
import {playing} from './nav';
import {clearNotInterested} from './not-interested';
import {startPlaylists} from './playlists';
import {startPreferences} from './preferences';
import {forgetAllProgress} from './progress';
import {forgetSearches} from './searches';
import {loadShortcuts} from './shortcuts';

/** What can be cleared (`LocalData`), the first four chosen to start with,
 * as they leave no settings to redo. */
export const LOCAL_DATA = [
  {id: 'history', name: 'Watch history, searches and watch statistics'},
  {id: 'progress', name: 'Playback progress'},
  {id: 'recommendations', name: '“Not interested” marks'},
  {id: 'cache', name: 'Cache (video, thumbnails, translations)'},
  {id: 'account', name: 'Sign-ins (browser and Google) and AirPlay pairings'},
  {id: 'keys', name: 'Translation service API keys'},
  {id: 'settings', name: 'All settings (back to defaults)'},
] as const;
export type LocalData = (typeof LOCAL_DATA)[number]['id'];

/** The storage keys of the settings, appearance included. */
export const SETTINGS_KEYS = [
  'preferences',
  'filters',
  'looks',
  'skin',
  'font',
  'warmLight',
  'themeMode',
  'accent',
  'appIcon',
  'glass',
  'language',
  'exploreFilters',
  'exploreZones',
  'channelSorts',
];

/** "1.2 MB" (lib/models.dart `formatBytes`). */
export const formatBytes = (bytes: number): string =>
  LocalFiles.formatBytes(bytes);

/** The cache's size, as Clear cache says it. */
export async function cacheUsage(): Promise<string> {
  return formatBytes(await LocalFiles.cacheSize());
}

/** Empties the cache, with what Lumtub learned about videos when
 * [lookups]; what it did, to tell. */
export async function clearCache(lookups = false): Promise<string> {
  if (playing())
    return tr(
      "The cache can't be cleared during playback. Go back to the list first.",
    );
  try {
    Translate.clearCache();
    const done = await LocalFiles.clearCache(lookups);
    if (lookups) forgetBrandings();
    const freed = formatBytes(done.freed);
    if (done.keptForDownloads)
      return tr(
        "Cleared {0} of cache; yt-dlp's cache was kept while downloads are running.",
        freed,
      );
    return done.skipped === 0
      ? tr('Cleared {0} of cache.', freed)
      : tr(
          'Cleared {0} of cache; {1} files in use were left for next time.',
          freed,
          done.skipped,
        );
  } catch (error) {
    return tr('Could not clear the cache: {0}', String(error));
  }
}

/** Asks for a new place of the cache and whether what is in it moves too
 * (`changeCacheLocation`); what came of it, to tell, empty when cancelled. */
export async function changeCacheLocation(): Promise<string> {
  if (playing())
    return tr(
      'Go back to the list and stop the current video before moving the cache.',
    );
  try {
    const target = await LocalFiles.pickCacheFolder();
    if (!target) return '';
    const move = await confirm(
      tr('Move existing cache?'),
      tr(
        'New location: {0}\n\nOnly the thumbnail, temp file, yt-dlp and mpv cache folders created by Lumtub are moved.',
        target,
      ),
      tr('Move'),
      false,
      tr("Don't migrate"),
    );
    await LocalFiles.moveCache(target, move);
    return tr(
      "Cache location saved. yt-dlp's cache will use the new location on the next search.",
    );
  } catch (error) {
    return trMessage(String(error));
  }
}

/** Starts again with what Storage now holds. A phone has no restart, so
 * there every store is read again at once. */
export async function takeUpStored(after = 0): Promise<void> {
  if (!touchFirst) {
    setTimeout(() => Application.restart(), after);
    return;
  }
  await readStored();
}

/** Reads every store again, before one of them saves the old values back. */
async function readStored(): Promise<void> {
  loadShortcuts('');
  skin.set(START_SKIN);
  font.set('auto');
  const glass = JSON.parse((await Storage.getItem('glass')) ?? '{}') as {
    on?: boolean;
    clarity?: number;
    whole?: boolean;
    blur?: boolean;
  };
  glassOn.set(glass.on ?? false);
  glassClarity.set(Math.min(1, Math.max(0, glass.clarity ?? 0.7)));
  glassWhole.set(glass.whole ?? false);
  glassBlur.set(glass.blur ?? true);
  await startPreferences();
  await Promise.all([
    startLanguage(),
    readAppearance(),
    readLooks(),
    readFilters(),
    startExploreFilters(),
    startExploreZones(),
    startChannelPlayback(),
    startChannelSorts(),
    startFollows(),
    startPlaylists(),
    startGroups(),
  ]);
  useAppIcon((await Storage.getItem('appIcon')) ?? 'classic');
}

/** Puts every setting back to its default. */
export async function resetSettings(): Promise<void> {
  await Promise.all(SETTINGS_KEYS.map(key => Storage.removeItem(key)));
  await readStored();
}

/** Removes [kinds] from this computer; what Clear cache said, if it ran. */
export async function clearLocalData(
  kinds: readonly LocalData[],
): Promise<string> {
  // Playback holds the cache, so nothing at all is cleared then.
  if (kinds.includes('cache') && playing())
    return tr(
      "The cache can't be cleared during playback. Go back to the list first.",
    );
  Logs.write('info', `Clearing local data: ${kinds.join(', ')}`);
  let said = '';
  if (kinds.includes('history')) {
    forgetAll();
    forgetSearches();
    try {
      WatchTime.clear();
    } catch {
      // Nothing counted yet.
    }
  }
  if (kinds.includes('progress')) forgetAllProgress();
  if (kinds.includes('recommendations')) {
    clearNotInterested();
    forgetForYou();
    await Storage.removeItem(KEPT_FEED);
  }
  if (kinds.includes('cache')) {
    said = await clearCache(true);
    await forgetFeed();
  }
  if (kinds.includes('account')) {
    webSignOut(false);
    await googleSignOut(false);
    Network.forgetPairings();
    Scrobble.disconnect();
  }
  if (kinds.includes('keys')) {
    try {
      Network.forgetTranslationKeys();
    } catch (error) {
      said = trMessage(String(error));
    }
  }
  if (kinds.includes('settings')) {
    forgetChannels();
    await resetSettings();
  }
  return said;
}
