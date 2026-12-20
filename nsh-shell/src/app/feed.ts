// The subscription feed, kept for the session (lib/library_controller.dart
// `refreshFeed`): opening Subscriptions again within Settings' interval, or
// with automatic refresh off, shows what was read last instead of asking
// YouTube again.
import {signal} from 'nsh';
import {YouTube, type VideoSummary} from 'lumtub-native';
import {follows} from './follows';
import {language} from './l10n';
import {feedAutoRefresh, feedRefreshMinutes} from './preferences';

export const feedVideos = signal<VideoSummary[]>([]);
/** Each channel's place in the feed by its newest video, 0 for the newest
 * (`rankInFeed`). */
export function feedRank(): Map<string, number> {
  const rank = new Map<string, number>();
  for (const video of feedVideos())
    if (video.channelId && !rank.has(video.channelId))
      rank.set(video.channelId, rank.size);
  return rank;
}
export const feedLoading = signal(false);
export const feedError = signal<unknown>(undefined);
/** What the feed was read for: the channels and the language. */
let readFor = '';
/** When it was read, in milliseconds; 0 for never. */
let readAt = 0;
let reading = 0;

const wanted = () =>
  `${follows()
    .map(c => c.id)
    .join()} ${language()}`;

/** Reads the feed from YouTube now. */
export async function refreshFeed(): Promise<void> {
  const key = wanted();
  const ids = follows().map(c => c.id);
  const serial = ++reading;
  feedLoading.set(true);
  feedError.set(undefined);
  try {
    const videos =
      ids.length > 0 ? await YouTube.subscriptions(ids, language()) : [];
    if (serial !== reading) return;
    feedVideos.set(videos);
    readFor = key;
    readAt = Date.now();
  } catch (e) {
    if (serial === reading) feedError.set(e);
  } finally {
    if (serial === reading) feedLoading.set(false);
  }
}

/** Subscriptions opened: reads the feed when it was never read for these
 * channels, or when automatic refresh is on and the interval has passed. */
export function openFeed(): void {
  const stale = Date.now() - readAt > feedRefreshMinutes() * 60_000;
  if (readFor !== wanted() || (feedAutoRefresh() && stale)) void refreshFeed();
}
