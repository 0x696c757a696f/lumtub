// What "For you" and Explore's For you and New creators learn from
// (`HomeFeed._tasteHistory`): the history, Favorites, the followed channels
// and the searches made, on this device.
import {effect, lifecycle, signal, Storage, untracked} from 'nsh';
import {
  HomeFeed,
  type FeedStep,
  type ForYou,
  type ForYouAsk,
  type SavedFeed,
  type VideoSummary,
} from 'lumtub-native';
import {account, whenLeft} from './account';
import {feedVideos} from './feed';
import {touchFirst} from './form';
import {follows} from './follows';
import {history} from './history';
import {language, tr} from './l10n';
import {notInterested} from './not-interested';
import {FAVORITES, playlist} from './playlists';
import {
  feedShorts,
  feedSource,
  homeAutoRefresh,
  homeFeed,
  incognito,
} from './preferences';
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
    account: account().webSignedIn,
    source: feedSource(),
  };
}

/** Whether "For you" is the account's YouTube home feed alone. */
export function youtubeOnly(): boolean {
  return account().webSignedIn && feedSource() === 'youtube';
}

/** Where the last "For you" is kept for the next launch. */
export const KEPT_FEED = 'forYou';

/** The "For you" shown (lib/app/home_feed.dart); the Rust side decides
 * what is in it. */
export const forYou = signal<ForYou>({
  videos: [],
  reasons: [],
  seenFrom: '',
  canGrow: false,
});
/** The sources are being read. */
export const readingForYou = signal(false);
let reading: Promise<void> | undefined;

/** Keeps the feed for the next launch. */
export async function keepForYou(): Promise<void> {
  const saved = HomeFeed.saved();
  if (saved) await Storage.setItem(KEPT_FEED, JSON.stringify(saved));
}

/** Takes the feed the last launch kept, when none is shown. */
export async function restoreForYou(): Promise<void> {
  if (forYou().videos.length > 0) return;
  try {
    const kept = JSON.parse(
      (await Storage.getItem(KEPT_FEED)) ?? 'null',
    ) as SavedFeed | null;
    if (kept?.videos.length)
      HomeFeed.restore(
        {
          ...kept,
          shownAt: kept.shownAt ?? 0,
          next: kept.next ?? [],
          nextReasons: kept.nextReasons ?? [],
        },
        homeAutoRefresh(),
      );
  } catch {
    // No feed kept, or an unreadable one: the sources are read.
  }
}

/** Reads the sources as [how] says (`anew`, `keep`, `ahead`); one reading
 * at a time, a second ask waits for it. */
export function readForYou(how: string): Promise<void> {
  if (reading) return reading;
  readingForYou.set(true);
  reading = (async () => {
    try {
      forYou.set(await HomeFeed.gather(forYouAsk(), how, language()));
      void keepForYou();
    } finally {
      reading = undefined;
      readingForYou.set(false);
    }
  })();
  return reading;
}

/** Shows what [step] gives, and reads the sources when it says to. */
export function takeStep(step: FeedStep): Promise<void> {
  forYou.set(step.feed);
  return step.gather ? readForYou(step.gather) : Promise.resolve();
}

/** The end of the feed came near. */
export async function moreForYou(): Promise<void> {
  if (readingForYou()) return;
  await takeStep(await HomeFeed.loadMore(forYouAsk(), language()));
}

/** Forgets the feed shown, as when its data is cleared. */
export function forgetForYou() {
  HomeFeed.start(touchFirst);
  forYou.set({videos: [], reasons: [], seenFrom: '', canGrow: false});
}

/** Starts "For you" afresh, and keeps it when the app goes to the
 * background, where the system may end it without notice. Coming back
 * reads nothing. */
export function startForYou() {
  forgetForYou();
  effect(() => {
    if (lifecycle() === 'background') void untracked(keepForYou);
  });
  // The video just left steers what comes next.
  whenLeft(({id, position, duration}) => {
    if (!homeFeed() || incognito()) return;
    HomeFeed.learn(forYouAsk(), id, position, duration, language())
      .then(feed => forYou.set(feed))
      .catch(() => undefined);
  });
}
