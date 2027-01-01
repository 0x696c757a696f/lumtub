import {formatAgo} from '../app/ago';
import {
  computed,
  createMotion,
  effect,
  type JSX,
  Scroll,
  signal,
  Text,
  untracked,
  View,
} from 'nsh';
import {HomeFeed, Logs, YouTube, type VideoSummary} from 'lumtub-native';
import {
  forYou,
  forYouAsk,
  youtubeOnly,
  forYouVideos,
  moreForYou,
  readForYou,
  readingForYou,
  restoreForYou,
  takeStep,
} from '../app/for-you';
import {stillListed} from '../app/filters';
import {touchFirst} from '../app/form';
import {focusSearch} from '../shell/TopBar';
import {forget, history} from '../app/history';
import {keyNames, language, tr, trMessage} from '../app/l10n';
import {navigate, page as shown} from '../app/nav';
import {follows} from '../app/follows';
import {FAVORITES, playlist} from '../app/playlists';
import {say} from '../app/say';
import {searches} from '../app/searches';
import {dismiss, notInterested} from '../app/not-interested';
import {
  focusHome,
  feedSource,
  homeAutoRefresh,
  preferencesRead,
  homeContinue,
  homeFeed,
  homeRecent,
  recordHistory,
  useSwitch,
} from '../app/preferences';
import {forget as forgetProgress, resumeAt} from '../app/progress';
import {
  Button,
  display,
  motionReduced,
  Notice,
  space,
  type,
  VideoGrid,
  VideoShelf,
  Thumbnail,
  smoothWheel,
  displayWeight,
} from '../ui';
import {tvFocusedVideo} from '../ui/TvVideoCard';
import {age, audience, readReason, ReasonTag} from '../ui/VideoCard';
import {titleFor} from '../app/dearrow';
import {tv, TV} from '../app/tv';
import {Feed, PagedList} from './feed';

/** Each run's home feed starts somewhere else in the topics. */
const seed = Math.floor(Date.now() / 1000) % 100_000;

/** "For you" (lib/app/home_feed.dart): picked on this device from the
 * history, Favorites, the followed channels and what YouTube suggests next
 * to them, each with why. It scrolls on; Shuffle turns to a new page, and
 * "Not interested" hides a video. */
function ForYouFeed(props: {
  onOpen: (video: VideoSummary) => void;
  header: () => JSX.Element;
}) {
  const round = signal(0);
  let gatheredRound = 0;
  const reasons = computed(
    () =>
      new Map(forYou().videos.map((v, i) => [v.id, forYou().reasons[i] ?? ''])),
  );
  effect(() => {
    const now = reasons();
    const videos = forYou().videos;
    untracked(() => {
      heroReasons.set(now);
      forYouVideos.set(videos);
    });
  });
  /** Reads behind the videos shown; a failure leaves them. */
  const behind = (read: Promise<void>) =>
    void read.catch(error =>
      Logs.write('warn', `For you: ${trMessage(error)}`),
    );
  /** A read the user asked for: the videos shown stay, and why there are
   * no new ones is said. */
  const asked = (read: () => Promise<void>) =>
    void read().catch(error =>
      say(tr("Couldn't load recommendations: {0}", trMessage(error)), {
        label: tr('Retry'),
        run: () => asked(read),
      }),
    );
  const first = async () => {
    await preferencesRead;
    await restoreForYou();
    const anew = untracked(round) !== gatheredRound;
    gatheredRound = untracked(round);
    const step = HomeFeed.open(forYouAsk(), homeAutoRefresh());
    const read = takeStep(anew ? {...step, gather: 'anew'} : step);
    // With nothing to show the page waits, and says why it failed.
    if (forYou().videos.length === 0) await read;
    else behind(read);
    return {continuation: null};
  };
  const shuffle = async () => {
    if (readingForYou()) return;
    asked(() => HomeFeed.shuffle(forYouAsk()).then(takeStep));
  };
  const heading = (_: () => unknown, loading: () => boolean) => (
    <View>
      {props.header()}
      <VideoShelf
        title={tr('For you')}
        subtitle={
          (loading() || readingForYou()) && forYou().videos.length === 0
            ? tr('Picking from your watch history…')
            : touchFirst
              ? undefined
              : youtubeOnly()
                ? tr(
                    "What YouTube recommends to your account, in YouTube's order",
                  )
                : tr(
                    'Picked on this device from what you watch; right-click a video for "Not interested"',
                  )
        }
        videos={[]}
        onOpen={props.onOpen}
        action={
          <Button
            label={tr('Shuffle')}
            icon="shuffle"
            variant="ghost"
            disabled={readingForYou() || forYou().videos.length === 0}
            onPress={() => void shuffle()}
          />
        }
      />
    </View>
  );
  return (
    <PagedList
      key={`for-you:${language()}:${feedSource()}:${round()}`}
      live
      failure={why => tr("Couldn't load recommendations: {0}", why)}
      skeletonRows={2}
      first={first}
      next={() => moreForYou().then(() => ({continuation: null}))}
      items={() => forYou().videos}
      shown={videos => stillListed(videos, 'feed')}
      list={(videos, onEnd, header, footer) => (
        <VideoGrid
          onRefresh={() => asked(() => readForYou('ahead'))}
          refreshing={readingForYou()}
          wholeRows={forYou().canGrow || readingForYou()}
          seenFrom={forYou().seenFrom}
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
 * picture large at the right, faded out at two sides, and its whole title,
 * channel, views, length and why it was picked at the left; [first] until
 * a card takes the focus. */
function TvHero(props: {first: VideoSummary}) {
  const video = () => tvFocusedVideo() ?? props.first;
  const facts = () =>
    [audience(video()), age(video()), video().live ? '' : video().length]
      .filter(part => part)
      .join(' · ');
  const picture = (TV.heroHeight * 16) / 9;
  // Another video fades in, not there at once.
  const fade = createMotion();
  const shownId = computed(() => video().id);
  effect(() => {
    shownId();
    if (!untracked(motionReduced))
      void fade.play({duration: 250, keyframes: {opacity: [0, 1]}});
  });
  return (
    <View
      style={{
        height: TV.heroHeight,
        justifyContent: 'flex-end',
        opacity: fade.opacity,
      }}
    >
      <View
        accessible={false}
        style={{
          position: 'absolute',
          right: 0,
          top: 0,
          bottom: 0,
          width: picture,
          maskImage: 'linear-gradient(to right, transparent, #000 50%)',
        }}
      >
        <View
          style={{maskImage: 'linear-gradient(to top, transparent, #000 45%)'}}
        >
          <Thumbnail video={video()} />
        </View>
      </View>
      <View
        style={{
          paddingLeft: space.xl,
          paddingRight: picture * 0.55,
          paddingBottom: space.sm + 2,
          gap: space.xs,
        }}
      >
        <Text
          class="text-muted-foreground"
          style={{fontSize: type.body, fontWeight: '600', numberOfLines: 1}}
        >
          {video().channel}
        </Text>
        <Text
          class="text-foreground font-display"
          style={{
            fontSize: display.sm,
            fontWeight: displayWeight('600'),
            lineHeight: 32,
            marginBottom: space.xs,
            numberOfLines: 2,
          }}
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
          : keyNames(
              tr(
                'Search YouTube, or paste a video link to play it. Press Ctrl+K to search anytime.',
              ),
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
  const unfinished = () => {
    if (!homeContinue()) return [];
    // With the feed below, the history only needs a short row.
    const wanted = homeFeed() ? 4 : 8;
    const found: VideoSummary[] = [];
    for (const e of history()) {
      if (resumeAt(e.video.id) > 0) found.push(e.video);
      if (found.length === wanted) break;
    }
    return found;
  };
  const recent = () =>
    homeRecent()
      ? history()
          .slice(0, homeFeed() ? 6 : 12)
          .map(e => e.video)
      : [];
  /** When the shelves' videos were watched. */
  const watchedAt = computed(() => {
    const listed = new Set([...unfinished(), ...recent()].map(v => v.id));
    return new Map(
      history()
        .filter(e => listed.has(e.video.id))
        .map(e => [e.video.id, formatAgo(e.at)]),
    );
  });
  const shelves = () => (
    <View>
      <If when={unfinished().length > 0}>
        <VideoShelf
          title={tr('Continue watching')}
          subtitle={tr('Pick up where you left off')}
          videos={unfinished()}
          watched={watchedAt()}
          all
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
          watched={watchedAt()}
          all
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
      action={{
        label: touchFirst ? tr('Search') : keyNames(tr('Search (Ctrl+K)')),
        icon: 'magnifyingGlass',
        onPress: focusSearch,
      }}
      extra={
        <View
          style={{
            flexDirection: 'row',
            flexWrap: 'wrap',
            justifyContent: 'center',
            gap: space.sm,
          }}
        >
          <Button
            label={tr('Subscriptions')}
            variant="ghost"
            onPress={() => navigate({name: 'subscriptions'})}
          />
          <Button
            label={tr('Watch later and playlists')}
            variant="ghost"
            onPress={() => navigate({name: 'playlists'})}
          />
          <Button
            label={tr('Show the home page')}
            variant="ghost"
            onPress={() => useSwitch(focusHome, false)}
          />
        </View>
      }
    />
  );
  /** Whether "For you" has nothing to pick by: the start topics show. */
  const nothingToGoBy = () =>
    !youtubeOnly() &&
    history().length === 0 &&
    follows().length === 0 &&
    !playlist(FAVORITES)?.items.length &&
    !(recordHistory() && searches().length > 0);
  /** The start topics' first video, for a TV's details. */
  const startFirst = signal<VideoSummary | undefined>(undefined);
  // Back on Home, "For you" is read again once it is old.
  let here = true;
  effect(() => {
    const now = shown().name === 'home';
    if (now && !here)
      untracked(() => {
        if (focusHome() || !homeFeed() || nothingToGoBy()) return;
        void takeStep(HomeFeed.open(forYouAsk(), homeAutoRefresh())).catch(
          error => Logs.write('warn', `For you: ${trMessage(error)}`),
        );
      });
    here = now;
  });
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
              smoothWheel={smoothWheel()}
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
          when={nothingToGoBy()}
          else={<ForYouFeed onOpen={props.onOpen} header={shelves} />}
        >
          <Feed
            key={`home:${language()}`}
            rules="feed"
            skeletonRows={2}
            first={async () => {
              const found = await YouTube.home(seed, 0, language());
              startFirst.set(found.videos[0]);
              return found;
            }}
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
  const first = () =>
    unfinished()[0] ??
    recent()[0] ??
    (homeFeed() ? (forYouVideos()[0] ?? startFirst()) : undefined) ??
    tvFocusedVideo() ??
    undefined;
  return (
    <View style={{flex: 1}}>
      <If when={tv() && !focusHome() ? first() : undefined}>
        {video => <TvHero first={video()} />}
      </If>
      <View style={{flex: 1}}>{page()}</View>
    </View>
  );
}
