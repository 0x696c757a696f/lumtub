// The subscription feed, kept for the session (lib/library_controller.dart
// `refreshFeed`): opening Subscriptions again within Settings' interval, or
// with automatic refresh off, shows what was read last instead of asking
// YouTube again. Its first videos are kept for the next launch, which shows
// them while it reads.
import {computed, signal, Storage, untracked} from 'nsh';
import {ListOrder, VideoFacts, type VideoSummary} from 'lumtub-native';
import {fillPictures, follows} from './follows';
import {language} from './l10n';
import {lowResource} from './looks';
import {feedAutoRefresh, feedRefreshMinutes} from './preferences';

/** Where the feed's first videos are kept, and how many. */
export const KEPT_SUBSCRIPTIONS = 'subscriptionFeed';
const KEPT = 60;
/** How many videos are asked at a time whether they are live, each answer
 * showing before the next are asked. */
const LOOKS = 12;

const read = signal<VideoSummary[]>([]);
/** The videos found live: the channels' feeds do not say. */
const liveNow = signal<ReadonlySet<string>>(new Set());
/** When the streams and premieres found not yet started are scheduled. */
const startsAt = signal<ReadonlyMap<string, number>>(new Map());
export const feedVideos = computed(() => {
  const live = liveNow();
  const starts = startsAt();
  return live.size === 0 && starts.size === 0
    ? read()
    : read().map(v => {
        if (live.has(v.id)) return {...v, live: true};
        const at = starts.get(v.id);
        return at == null ? v : {...v, starts: at};
      });
});
/** Each channel's place in the feed by its newest video, 0 for the newest
 * (`rankInFeed`). */
export function feedRank(): Map<string, number> {
  return new Map(
    ListOrder.feedRank(feedVideos().map(v => v.channelId)).map((id, at) => [
      id,
      at,
    ]),
  );
}
export const feedLoading = signal(false);
export const feedError = signal<unknown>(undefined);
/** The followed channels the last read got no feed from. */
export const feedFailures = signal<string[]>([]);
/** What the feed was read for: the channels and the language. */
let readFor = '';
/** When it was read, in milliseconds; 0 for never. */
let readAt = 0;
let reading = 0;

const wanted = () =>
  `${follows()
    .map(c => c.id)
    .join()} ${language()}`;

/** Keeps the first videos for the next launch, and as many again of the
 * later ones that are live or scheduled, so their marks are not lost. */
function keep(): void {
  const all = untracked(feedVideos);
  const videos = [
    ...all.slice(0, KEPT),
    ...all
      .slice(KEPT)
      .filter(v => v.live || v.starts != null)
      .slice(0, KEPT),
  ];
  void Storage.setItem(KEPT_SUBSCRIPTIONS, JSON.stringify(videos));
}

/** Shows what the last launch kept of the channels still followed, when
 * nothing was read yet. */
async function restore(): Promise<void> {
  try {
    const kept: unknown = JSON.parse(
      (await Storage.getItem(KEPT_SUBSCRIPTIONS)) ?? '[]',
    );
    if (!Array.isArray(kept) || read().length > 0) return;
    const followed = new Set(follows().map(c => c.id));
    const videos = (kept as VideoSummary[]).filter(v =>
      followed.has(v?.channelId),
    );
    liveNow.set(new Set(videos.filter(v => v.live).map(v => v.id)));
    read.set(videos.map(v => ({...v, live: false})));
  } catch {
    // Nothing kept, or unreadable: the page waits for the feed.
  }
}

/** Forgets the feed shown and what is kept of it. */
export async function forgetFeed(): Promise<void> {
  reading++;
  readFor = '';
  feedLoading.set(false);
  read.set([]);
  liveNow.set(new Set());
  startsAt.set(new Map());
  await Storage.removeItem(KEPT_SUBSCRIPTIONS);
}

/** Asks which of the feed's newest videos are live now (`_markLive`), until
 * the feed is read again. */
async function lookForLive(serial: number): Promise<void> {
  if (lowResource()) return;
  const ids = VideoFacts.toLook(read(), [...liveNow()]);
  for (let i = 0; i < ids.length; i += LOOKS) {
    const {live, over, upcoming} = await madeLive(ids.slice(i, i + LOOKS));
    if (serial !== reading) return;
    if (upcoming?.length) {
      startsAt.set(
        new Map([
          ...startsAt(),
          ...upcoming.map(
            (u: {id: string; starts: number}) => [u.id, u.starts] as const,
          ),
        ]),
      );
      keep();
    }
    const now = liveNow();
    if (live.some(id => !now.has(id)) || over.some(id => now.has(id))) {
      const next = new Set([...now, ...live]);
      for (const id of over) next.delete(id);
      liveNow.set(next);
      keep();
    }
  }
}

/** Reads the feed from YouTube now. */
export async function refreshFeed(): Promise<void> {
  const key = wanted();
  const ids = follows().map(c => c.id);
  const serial = ++reading;
  feedLoading.set(true);
  feedError.set(undefined);
  try {
    const {videos, failed} =
      ids.length > 0
        ? await madeUp(ids)
        : {videos: [], failed: []};
    if (serial !== reading) return;
    read.set(videos);
    feedFailures.set(failed);
    readFor = key;
    readAt = Date.now();
    keep();
    void lookForLive(serial);
    if (!lowResource()) void fillPictures();
  } catch (e) {
    if (serial === reading) feedError.set(e);
  } finally {
    if (serial === reading) feedLoading.set(false);
  }
}

/** "For you" is gathering: the videos kept from the last launch, else the
 * feed read now. */
export async function feedForYou(): Promise<void> {
  if (read().length === 0) await restore();
  if (read().length === 0 && !feedLoading()) await refreshFeed();
}

/** Subscriptions opened: reads the feed when it was never read for these
 * channels, or when automatic refresh is on and the interval has passed. */
export async function openFeed(): Promise<void> {
  if (readAt === 0 && read().length === 0) await restore();
  const stale = Date.now() - readAt > feedRefreshMinutes() * 60_000;
  if (readFor !== wanted() || (feedAutoRefresh() && stale)) await refreshFeed();
}

let round = 0;
const base = 1798600000;
export function madeVideos(of: number): VideoSummary[] {
  const newer = of * 7;
  return Array.from({length: 180 + newer}, (_, i) => {
    const n = 180 + newer - i;
    const c = n % 30;
    return {
      id: `vid${n}`.padEnd(11, 'x'),
      kind: 'video', members: false, playlist: '', title: `V${n} channel ${c}`,
      channel: `Channel ${c}`,
      channelId: `UC${String(c).padStart(22, '0')}`,
      seconds: 100 + n,
      views: n,
      live: false,
      length: '1:40',
      count: `${n} views`,
      thumbnail: '',
      published: base + n * 60,
    } as unknown as VideoSummary;
  });
}
async function madeUp(ids: string[]) {
  round += 1;
  await new Promise(r => setTimeout(r, 1500));
  return {videos: madeVideos(round), failed: round % 2 ? ids.slice(0, 2) : []};
}
async function madeLive(ids: string[]) {
  await new Promise(r => setTimeout(r, 250));
  return {
    live: ids.filter((_, i) => i % 9 === 4),
    over: [] as string[],
    upcoming: [] as {id: string; starts: number}[],
  };
}
