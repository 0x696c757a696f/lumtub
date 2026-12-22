import {
  computed,
  effect,
  Image,
  type JSX,
  Scroll,
  signal,
  Storage,
  Text,
  token,
  untracked,
  View,
} from 'nsh';
import {YouTube, type ForYou, type VideoSummary} from 'lumtub-native';
import {forYouAsk, forYouVideos} from '../app/for-you';
import {touchFirst} from '../app/form';
import {focusSearch} from '../shell/TopBar';
import {forget, history} from '../app/history';
import {language, tr} from '../app/l10n';
import {navigate} from '../app/nav';
import {dismiss, notInterested} from '../app/not-interested';
import {
  focusHome,
  homeAutoRefresh,
  preferencesRead,
  homeContinue,
  homeFeed,
  homeRecent,
} from '../app/preferences';
import {forget as forgetProgress, resumeAt} from '../app/progress';
import {
  Button,
  ButtonRow,
  display,
  Notice,
  space,
  type,
  VideoGrid,
  VideoShelf,
} from '../ui';
import {tvFocusedVideo} from '../ui/TvVideoCard';
import {age, audience, readReason, ReasonTag} from '../ui/VideoCard';
import {thumbnailFor, titleFor} from '../app/dearrow';
import {tv, TV} from '../app/tv';
import {Feed, PagedList} from './feed';

/** Each run's home feed starts somewhere else in the topics. */
const seed = Math.floor(Date.now() / 1000) % 100_000;
/** The most videos looked through for unfinished ones. */
const LOOK_BACK = 200;
/** Videos a page of "For you" shows (`HomeFeed.pageSize`). */
const PAGE = 24;
/** How many of the videos shown stay below the new ones of a refresh. */
const SEEN = 48;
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
  const feed = signal<ForYou>({videos: [], reasons: [], seenFrom: ''});
  /** The next read is a pull to refresh: the new videos come above the
   * ones seen before (`ahead`). */
  let ahead = false;
  const reasons = computed(
    () => new Map(feed().videos.map((v, i) => [v.id, feed().reasons[i] ?? ''])),
  );
  effect(() => {
    const now = reasons();
    const videos = feed().videos;
    untracked(() => {
      heroReasons.set(now);
      forYouVideos.set(videos);
    });
  });
  const pageOf = (start: number): ForYouPage => {
    const end = start + PAGE;
    return {
      videos: feed().videos.slice(start, end),
      continuation: end < feed().videos.length ? String(end) : null,
    };
  };
  const first = async (): Promise<ForYouPage> => {
    await preferencesRead;
    const ask = forYouAsk();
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
    const seen = ahead
      ? feed()
          .videos.slice(0, SEEN)
          .map((video, i) => ({video, reason: feed().reasons[i] ?? ''}))
      : [];
    const again =
      asked ||
      ahead ||
      gatheredAt === 0 ||
      (homeAutoRefresh() && Date.now() - gatheredAt > STALE_MS);
    ahead = false;
    const gathered = await YouTube.forYou(
      {...ask, seen},
      untracked(shuffles),
      again,
      language(),
    );
    // A pick that finds nothing leaves the videos shown before on the page.
    if (gathered.videos.length > 0 || feed().videos.length === 0) {
      feed.set(gathered);
    }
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
        subtitle={
          touchFirst
            ? undefined
            : tr(
                'Picked on this device from what you watch; right-click a video for "Not interested"',
              )
        }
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
      list={(videos, onEnd, header, footer, refresh) => (
        <VideoGrid
          onRefresh={() => {
            ahead = true;
            refresh.onRefresh();
          }}
          refreshing={refresh.refreshing}
          seenFrom={feed().seenFrom}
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
      empty={
        <Notice
          icon="playCircle"
          title={tr('No new videos yet')}
          action={{
            label: tr('Pick again'),
            icon: 'arrowsClockwise',
            onPress: () => round.set(round() + 1),
          }}
        />
      }
      header={heading}
    />
  );
}

/** Why "For you" picked each video, for the TV's details above the rows. */
export const heroReasons = signal(new Map<string, string>());

/** What the focused card is about, above a TV's rows (`TvHero`): its
 * picture large at the right, faded into the page, and its whole title,
 * channel, views, length and why it was picked at the left; [first] until
 * a card takes the focus. */
function TvHero(props: {first: VideoSummary}) {
  const video = () => tvFocusedVideo() ?? props.first;
  const facts = () =>
    [audience(video()), age(video()), video().live ? '' : video().length]
      .filter(part => part)
      .join(' · ');
  const picture = (TV.heroHeight * 16) / 9;
  const page = () => token('background').slice(0, 7);
  return (
    <View style={{height: TV.heroHeight, justifyContent: 'flex-end'}}>
      <View
        accessible={false}
        style={{
          position: 'absolute',
          right: 0,
          top: 0,
          bottom: 0,
          width: picture,
        }}
      >
        <Image
          src={thumbnailFor(video())}
          accessible={false}
          style={{width: '100%', height: '100%', objectFit: 'cover'}}
        />
        <View
          style={{
            position: 'absolute',
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
            backgroundImage: `linear-gradient(to right, ${page()}, ${page()}00 50%), linear-gradient(to top, ${page()}, ${page()}00 45%)`,
          }}
        />
      </View>
      <View
        style={{
          paddingLeft: space.xl,
          paddingRight: picture * 0.55,
          paddingBottom: space.sm,
          gap: space.xs,
        }}
      >
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.title, numberOfLines: 1}}
        >
          {video().channel}
        </Text>
        <Text
          class="text-foreground font-display"
          style={{fontSize: display.md, fontWeight: '700', numberOfLines: 2}}
        >
          {titleFor(video())}
        </Text>
        <View
          style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}
        >
          <If when={facts()}>
            <Text class="text-muted-foreground" style={{fontSize: type.body}}>
              {facts()}
            </Text>
          </If>
          <If when={readReason(heroReasons().get(video().id))}>
            {reason => <ReasonTag label={reason().text} wide />}
          </If>
        </View>
      </View>
    </View>
  );
}

/** What a first start shows in place of videos (`_Welcome`): what to do,
 * and the button that goes to the search box. */
function Welcome() {
  return (
    <Notice
      icon="magnifyingGlass"
      title={tr('What do you want to watch?')}
      detail={
        touchFirst
          ? tr('Search YouTube, or paste a video link')
          : tr(
              'Search YouTube, or paste a video link to play it. Press Ctrl+K to search anytime.',
            )
      }
      action={{
        label: tr('Start searching'),
        icon: 'magnifyingGlass',
        onPress: focusSearch,
      }}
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
  const page = () => (
    <If when={!focusHome()} else={focus}>
      <If
        when={homeFeed()}
        else={
          <If
            when={unfinished().length > 0 || recent().length > 0}
            else={<Welcome />}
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
  // A TV's home: what the focused card is about above, the rows under it.
  const first = () => unfinished()[0] ?? recent()[0] ?? forYouVideos()[0];
  return (
    <View style={{flex: 1}}>
      <If when={tv() ? first() : undefined}>
        {video => <TvHero first={video()} />}
      </If>
      <View style={{flex: 1}}>{page()}</View>
    </View>
  );
}
