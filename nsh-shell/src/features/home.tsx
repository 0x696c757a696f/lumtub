import {type JSX, Scroll, signal, Storage, untracked, View} from 'nsh';
import {YouTube, type ForYou, type VideoSummary} from 'lumtub-native';
import {feedVideos} from '../app/feed';
import {follows} from '../app/follows';
import {forget, history} from '../app/history';
import {language, tr} from '../app/l10n';
import {navigate} from '../app/nav';
import {dismiss, notInterested} from '../app/not-interested';
import {FAVORITES, playlist} from '../app/playlists';
import {searches} from '../app/searches';
import {
  feedShorts,
  focusHome,
  homeAutoRefresh,
  homeContinue,
  homeFeed,
  homeRecent,
} from '../app/preferences';
import {forget as forgetProgress, resumeAt, watched} from '../app/progress';
import {Button, ButtonRow, Notice, space, VideoGrid, VideoShelf} from '../ui';
import {Feed, PagedList} from './feed';

/** Each run's home feed starts somewhere else in the topics. */
const seed = Math.floor(Date.now() / 1000) % 100_000;
/** The most videos looked through for unfinished ones. */
const LOOK_BACK = 200;
/** The most history entries "For you" learns from (`_tasteHistory`). */
const TASTE_HISTORY = 600;
/** Videos a page of "For you" shows (`HomeFeed.pageSize`). */
const PAGE = 24;
/** How old "For you" may get before Auto-refresh gathers it again. */
const STALE_MS = 30 * 60_000;
/** Where the last "For you" is kept, shown at launch without Auto-refresh. */
const KEPT_FEED = 'forYou';
/** When "For you" was last gathered this run; 0 for not yet. */
let gatheredAt = 0;

async function keptFeed(): Promise<ForYou | null> {
  try {
    const kept = JSON.parse(
      (await Storage.getItem(KEPT_FEED)) ?? 'null',
    ) as ForYou | null;
    return kept &&
      Array.isArray(kept.videos) &&
      Array.isArray(kept.reasons) &&
      kept.videos.length > 0
      ? kept
      : null;
  } catch {
    return null;
  }
}

/** A page of "For you", cut from the whole feed. */
interface ForYouPage {
  videos: VideoSummary[];
  continuation: string | null;
}

/** "For you" (lib/app/home_feed.dart): picked on this device from the
 * history, Favorites, the followed channels and what YouTube suggests next
 * to them, each with why; Shuffle ranks the same videos again, Pick again
 * reads the sources anew, and "Not interested" hides a video. */
function ForYouFeed(props: {
  onOpen: (video: VideoSummary) => void;
  header: () => JSX.Element;
}) {
  const round = signal(0);
  const shuffles = signal(0);
  let gatheredRound = 0;
  const feed = signal<ForYou>({videos: [], reasons: []});
  const reasons = () =>
    new Map(feed().videos.map((v, i) => [v.id, feed().reasons[i] ?? '']));
  const pageOf = (start: number): ForYouPage => {
    const end = start + PAGE;
    return {
      videos: feed().videos.slice(start, end),
      continuation: end < feed().videos.length ? String(end) : null,
    };
  };
  const first = async (): Promise<ForYouPage> => {
    const hidden = notInterested();
    const ask = {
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
    };
    const asked = untracked(round) !== gatheredRound;
    const kept =
      !asked &&
      gatheredAt === 0 &&
      untracked(shuffles) === 0 &&
      !homeAutoRefresh()
        ? await keptFeed()
        : null;
    if (kept) {
      feed.set(kept);
      return pageOf(0);
    }
    const again =
      asked ||
      gatheredAt === 0 ||
      (homeAutoRefresh() && Date.now() - gatheredAt > STALE_MS);
    feed.set(await YouTube.forYou(ask, untracked(shuffles), again, language()));
    if (again) gatheredAt = Date.now();
    gatheredRound = untracked(round);
    void Storage.setItem(KEPT_FEED, JSON.stringify(feed()));
    return pageOf(0);
  };
  const heading = () => (
    <View>
      {props.header()}
      <VideoShelf
        title={tr('For you')}
        subtitle={tr(
          'Picked on this device from what you watch; right-click a video for "Not interested"',
        )}
        videos={[]}
        onOpen={props.onOpen}
        action={
          <ButtonRow>
            <Button
              label={tr('Shuffle')}
              icon="shuffle"
              variant="ghost"
              size="sm"
              onPress={() => shuffles.set(shuffles() + 1)}
            />
            <Button
              label={tr('Pick again')}
              icon="arrowsClockwise"
              iconOnly
              variant="ghost"
              size="sm"
              onPress={() => round.set(round() + 1)}
            />
          </ButtonRow>
        }
      />
    </View>
  );
  return (
    <PagedList
      key={`for-you:${language()}:${round()}:${shuffles()}`}
      first={first}
      next={(_, continuation) =>
        continuation ? Promise.resolve(pageOf(Number(continuation))) : null
      }
      items={page => page.videos}
      list={(videos, onEnd, header, footer) => (
        <VideoGrid
          videos={videos().filter(v => !notInterested().videos.includes(v.id))}
          onOpen={props.onOpen}
          onEnd={onEnd}
          onRemove={dismiss}
          removeLabel={tr('Not interested')}
          reasons={reasons()}
          header={header}
          footer={footer}
        />
      )}
      empty={<Notice icon="house" title={tr('Nothing found')} />}
      header={heading}
    />
  );
}

/** The home page (lib/ui/pages/video_pages.dart `HomeFeedPage`): videos
 * left unfinished, then the last ones watched, then the feed; before there
 * is any history, the Flutter app's start topics
 * (assets/search_phrases.json), a few at a time. */
export function HomePage(props: {onOpen: (video: VideoSummary) => void}) {
  const unfinished = () =>
    homeContinue()
      ? history()
          .slice(0, LOOK_BACK)
          .map(e => e.video)
          .filter(v => resumeAt(v.id) > 0)
          .slice(0, 8)
      : [];
  const recent = () =>
    homeRecent()
      ? history()
          .slice(0, 12)
          .map(e => e.video)
      : [];
  const shelves = () => (
    <View>
      <If when={unfinished().length > 0}>
        <VideoShelf
          title={tr('Continue watching')}
          subtitle={tr('Pick up where you left off')}
          videos={unfinished()}
          onOpen={props.onOpen}
          onRemove={v => forgetProgress(v.id)}
          removeLabel={tr('Remove from Continue watching')}
        />
      </If>
      <If when={recent().length > 0}>
        <VideoShelf
          title={tr('Recently watched')}
          subtitle={tr('From your watch history on this device')}
          videos={recent()}
          onOpen={props.onOpen}
          onRemove={v => forget(v.id)}
          removeLabel={tr('Remove from watch history')}
          action={
            <Button
              label={tr('View all')}
              variant="ghost"
              size="sm"
              onPress={() => navigate({name: 'history'})}
            />
          }
        />
      </If>
    </View>
  );
  const focus = (
    <Notice
      icon="personSimpleTaiChi"
      title={tr('Focus mode')}
      detail={tr(
        'No videos on the home page. Search for what you want to watch, or open Subscriptions and Watch later.',
      )}
    />
  );
  return (
    <If when={!focusHome()} else={focus}>
      <If
        when={homeFeed()}
        else={
          <If
            when={unfinished().length > 0 || recent().length > 0}
            else={<Notice icon="house" title={tr('Nothing found')} />}
          >
            <Scroll
              style={{flex: 1}}
              contentStyle={{
                paddingHorizontal: space.xl,
                paddingBottom: space.xl,
              }}
            >
              {shelves()}
            </Scroll>
          </If>
        }
      >
        <If
          when={history().length === 0}
          else={<ForYouFeed onOpen={props.onOpen} header={shelves} />}
        >
          <Feed
            key={`home:${language()}`}
            first={() => YouTube.home(seed, 0, language())}
            next={page =>
              page < 20 ? YouTube.home(seed, page, language()) : null
            }
            onOpen={props.onOpen}
            empty={<Notice icon="house" title={tr('Nothing found')} />}
            header={shelves}
          />
        </If>
      </If>
    </If>
  );
}
