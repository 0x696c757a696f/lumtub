// What Settings' "Clear local data" and "Reset all settings" remove
// (lib/app/settings_actions.dart `clearLocalData`, `resetSettings`).
import {Storage} from 'nsh';
import {Application} from 'nsh/desktop';
import {LocalFiles, Translate, WatchTime} from 'lumtub-native';
import {confirm} from '../ui/confirm';
import {forgetChannels} from './channel-playback';
import {forgetBrandings} from './dearrow';
import {forgetFeed} from './feed';
import {forgetForYou, KEPT_FEED} from './for-you';
import {forgetAll} from './history';
import {tr, trMessage} from './l10n';
import {playing} from './nav';
import {clearNotInterested} from './not-interested';
import {forgetAllProgress} from './progress';
import {forgetSearches} from './searches';

/** What can be cleared (`LocalData`), the first four chosen to start with,
 * as they leave no settings to redo. */
export const LOCAL_DATA = [
  {id: 'history', name: 'Watch history, searches and watch statistics'},
  {id: 'progress', name: 'Playback progress'},
  {id: 'recommendations', name: '“Not interested” marks'},
  {id: 'cache', name: 'Cache (video, thumbnails, translations)'},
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

/** Puts every setting back to its default; Lumtub starts again with them. */
export async function resetSettings(): Promise<void> {
  await Promise.all(SETTINGS_KEYS.map(key => Storage.removeItem(key)));
  Application.restart();
}

/** Removes [kinds] from this computer; what Clear cache said, if it ran. */
export async function clearLocalData(
  kinds: readonly LocalData[],
): Promise<string> {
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
  if (kinds.includes('settings')) {
    forgetChannels();
    await resetSettings();
  }
  return said;
}
