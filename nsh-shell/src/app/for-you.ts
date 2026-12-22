// What "For you" and Explore's For you and New creators learn from
// (`HomeFeed._tasteHistory`): the history, Favorites, the followed channels
// and the searches made, on this device.
import {signal} from 'nsh';
import type {ForYouAsk, VideoSummary} from 'lumtub-native';
import {feedVideos} from './feed';
import {follows} from './follows';
import {history} from './history';
import {tr} from './l10n';
import {notInterested} from './not-interested';
import {FAVORITES, playlist} from './playlists';
import {feedShorts} from './preferences';
import {watched} from './progress';
import {searches} from './searches';

/** The videos the home page's "For you" holds, for the watch page's related
 * list (`HomeFeed.items`). */
export const forYouVideos = signal<VideoSummary[]>([]);

/** The most history entries "For you" learns from. */
const TASTE_HISTORY = 600;

/** The ask for the core's taste; read when it is made. */
export function forYouAsk(): ForYouAsk {
  const hidden = notInterested();
  return {
    history: history()
      .slice(0, TASTE_HISTORY)
      .map(e => ({video: e.video, fraction: watched(e.video.id) ?? null})),
    favorites: playlist(FAVORITES)?.items ?? [],
    followed: follows().map(c => c.id),
    subscriptions: feedVideos(),
    searches: searches(),
    hidden: hidden.videos,
    hiddenChannels: hidden.channels,
    popular: tr('Popular'),
    shorts: feedShorts(),
    seen: [],
  };
}
