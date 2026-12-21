import {
  announce,
  cleanup,
  Clipboard,
  computed,
  effect,
  Image,
  type JSX,
  lifecycle,
  type MouseEvent,
  nativeComponent,
  type NativeComponentRef,
  platform,
  resource,
  signal,
  Text,
  untracked,
  View,
  type WheelEvent,
  windowSize,
} from 'nsh';
import {currentWindow} from 'nsh/desktop';
import {
  Church,
  Extras,
  Logs,
  Phone,
  PictureHealth,
  Screenshots,
  Scrobble,
  SubtitleList,
  Subtitles,
  VideoWords,
  YouTube,
  type Chapter,
  type Playable,
  type Subtitle,
  type VideoSummary,
} from 'lumtub-native';
import {keepAboveOnKde} from '../app/keep-above';
import {account, finishWatching, noteWatching, ratingOf} from '../app/account';
import {language, tr} from '../app/l10n';
import {
  back,
  navigate,
  playerLayout,
  playingAt,
  type WatchTarget,
} from '../app/nav';
import {say} from '../app/say';
import {shareLink} from '../app/share';
import {playbackText} from '../app/failures';
import {afterEnd, goesOn, hasNext, nextVideo, openPrevious} from '../app/queue';
import {PipControls, usePipWindow} from './pip';
import {
  autoFullscreen,
  autoPlay,
  exitFullscreenOnEnd,
  controlsHide,
  defaultQuality,
  defaultSpeed,
  defaultVolume,
  keyboardControls,
  playOrder,
  resumePlayback,
  seekSeconds,
  longSeekSeconds,
  useSubtitleLook,
  showComments,
  showRelated,
  speeds,
  audioOnlyInBackground,
  autoLightsOff,
  pauseOnMinimize,
  pipOnLeave,
  watchLaterAutoRemove,
  SPONSOR_CATEGORIES,
  sponsorBlock,
  sponsorCategories,
  secondLanguage,
  secondScale,
  subtitleLanguage,
  subtitleMode,
  knownLanguages,
  libassSubtitles,
  sponsorNotice,
  subtitleLook,
  picture,
  audioDelayMs,
  audioDevice,
  skipSilence,
  volumeBalance,
  upscaling,
  subtitlesOn,
  pipSubtitles,
  miniPlayerSubtitles,
  volumeMax,
  volumeStep,
  wheelGesture,
  rightClick,
  middleClick,
  smallPlayerSwipe,
  progressLine,
  showHeatmap,
  useAdjustment,
  danmaku,
  speakSubtitles,
  blurSecondary,
  learningMode,
  pauseEachLine,
  useDanmaku,
  incognito,
  matchFrameRate,
} from '../app/preferences';
import {type ChatFeed, followChat} from '../app/chat';
import {flyBullets} from '../app/danmaku';
import {UpcomingCard} from './upcoming-card';
import {ChatPanel} from './chat';
import {castSession, leaveCast} from '../app/cast';
import {askCast, CastBar} from './cast';
import {difficultyRevision, resumeStudy} from '../app/learning-study';
import {askDecodingWith, decoding} from '../app/decoding';
import {droppedCap} from '../app/picture-health';
import {flush, record, resumeAt, takeMoment} from '../app/progress';
import {countWatching, flushWatchTime} from '../app/watch-time';
import {learningState, sleepLearning} from '../app/learning';
import {LearningLine} from './learning-line';
import {UiSubtitle} from './ui-subtitle';
import {LearningDrawer} from './learning-drawer';
import {LineControls, StudyBar} from './study-bar';
import {createStudy} from './study';
import {warmNow} from '../app/appearance';
import {
  channelChoice,
  channelKey,
  rememberChannel,
} from '../app/channel-playback';
import {lightsOff} from '../app/lights';
import {isPhone, touchFirst, watchesLikePhone} from '../app/form';
import {tv, tvArrows} from '../app/tv';
import {TvBars} from './player-tv';
import {WaitingBars} from './waiting-bars';
import {type TouchPlayer, TouchSurface} from './player-touch';
import {likeFromPlayer} from './youtube-actions';
import {bindShortcuts} from '../app/shortcuts';
import {shortcutHelpOpen} from './shortcut-help';
import {noteDraft} from './video-notes';
import {clock} from '../app/clock';
import {barChapters} from '../app/summary';
import {ChapterMenu, chapterAt, chapterStep} from './chapters';
import {storyboardPreview} from './storyboard';
import {
  SubtitlePanel,
  SubtitleStylePanel,
  subtitleNames,
} from './subtitle-panel';
import {SubtitleListPanel} from './subtitle-list';
import {useSavedSpeech, withSpeech} from '../app/speech';
import {type PlayerFigures, PlayerStats} from './player-stats';
import {
  contains,
  FAVORITES,
  remove,
  toggle as toggleList,
  WATCH_LATER,
} from '../app/playlists';
import {
  Button,
  Dark,
  Icon,
  type IconName,
  moving,
  Notice,
  Pressable,
  pressTarget,
  ProgressBar,
  space,
  slopFor,
  Spinner,
  tint,
  type,
  VideoSeekBar,
  VideoSelect,
  VideoSlider,
} from '../ui';
import {
  SIDE_PANEL,
  THEATER_BESIDE,
  sideTab,
  subtitlesTab,
  THEATER_PANEL,
  theaterPanelOpen,
  VideoDetails,
  WatchPanel,
  WIDE,
} from './watch-details';
import {withoutAi} from '../app/ai-filter';
import {
  type AudioTrack,
  DanmakuPanel,
  MorePanel,
  type PanelState,
  SLEEP_AFTER,
  SLEEP_OFF,
} from './player-panel';

export type {WatchTarget};

/** The player's states (REQUIREMENTS.md section 2). */
type PlayerState =
  | 'idle'
  | 'loading'
  | 'buffering'
  | 'playing'
  | 'paused'
  | 'seeking'
  | 'ended'
  | 'error';

/** libmpv as a layer of the window (`ext/lumtub-native/src/player.rs`):
 * what is drawn after it, the controls here, lies over the picture.
 * Windows, Linux, Android, iPhone and iPad for now. On a phone `hasNext`
 * puts Next on the media notification or in Now Playing, whose Next and
 * Previous come back as `button`, and `pip` tells of the system's picture
 * in picture (`player_android.rs`, `player_ios.rs`). */
const Player = nativeComponent<
  {
    source: number | null;
    title: string;
    channel: string;
    thumbnail: string;
    hasNext: boolean;
  },
  {
    state: {state: PlayerState; message?: string};
    progress: {
      position: number;
      duration: number;
      buffered: number;
      time: string;
      length: string;
    };
    skipped: {category: string; to: number};
    tracks: {audio: AudioTrack[]};
    subText: {text: string};
    loop: {a: number | null; b: number | null};
    stats: PlayerFigures;
    aspect: {aspect: number; fps: number};
    secondText: {text: string};
    lineSound: {start: number; ok: boolean};
    button: {button: string};
    pip: {on: boolean};
  }
>('lumtub.player', {
  props: ['source', 'title', 'channel', 'thumbnail', 'hasNext'],
  events: [
    'state',
    'progress',
    'skipped',
    'tracks',
    'subText',
    'loop',
    'stats',
    'aspect',
    'secondText',
    'lineSound',
    'button',
    'pip',
  ],
});

/** Android's player: the system's picture in picture, and only the sound
 * in the background (`player_android.rs`). */
const ANDROID = platform.os === 'android';
/** The system's picture in picture, on Android and iOS (`player_ios.rs`
 * keeps only the sound in the background itself). */
const SYSTEM_PIP = ANDROID || platform.os === 'ios';

/** How long a screenshot is waited for before it counts as failed, and how
 * often its file is looked for, in milliseconds. */
const SCREENSHOT_WAIT = 3000;
const SCREENSHOT_POLL = 100;
/** How often the statistics are read, in milliseconds. */
const STATS_EVERY = 1000;
/** How often the frames dropped are counted, and how long a video plays
 * before they count, in milliseconds. */
const DROPS_EVERY = 10_000;
const SETTLE = 20_000;
/** A live stream is "behind" once further than this many seconds from its
 * newest moment (`AppController.liveBehind`), and "Back to live" lands this
 * many seconds before the end. */
const LIVE_BEHIND = 30;
const LIVE_EDGE = 3;
/** A loop shorter than this, in seconds, is not set (`markLoop`). */
const SHORTEST_LOOP = 0.5;

/** What the watch page plays: a video to resolve, or one resolved already
 * (the measured run's local file). */

/** How long "Skipped …" stays over the picture, in milliseconds. */
const SKIPPED_SHOWN = 3000;
/** How often where a video is gets remembered, in milliseconds. */
const RECORD_EVERY = 5000;
/** How long after its lines are read a video's difficulty is worked out, in ms. */
const READ_AFTER = 4000;
/** The controls' gradient, transparent to 75 % black. */
const SHADE = () => tint('video', 0.75);
/** The room at the sides of a framed picture (`AppStyle.pagePadding`). */
const PICTURE_MARGIN = space.xl;
/** Where the mini player sits over the page: 320 wide, 16:9, in the
 * bottom right corner (`MiniPlayer.width`, `margin`). */
const MINI_PLACE = {
  position: 'absolute',
  right: 12,
  bottom: 12,
  width: 320,
  height: 180,
} as const;
/** A phone's mini player: a bar across the bottom (`MiniPlayer.barHeight`). */
export const MINI_BAR = 64;
const MINI_BAR_PLACE = {
  position: 'absolute',
  left: 0,
  right: 0,
  bottom: 0,
  height: MINI_BAR,
} as const;

/** The watch page: the picture with its controls over it, the details
 * under it, and what plays next beside it in a wide window or under the
 * details in a narrow one (lib/ui/pages/watch_page.dart). */
export function WatchPage(props: {
  target: WatchTarget;
  /** Shown as the mini player over another page (lib/ui/mini_player.dart). */
  mini?: boolean;
  onOpen: (video: VideoSummary, from?: VideoSummary[]) => void;
  /** Back to the watch page, from the mini player. */
  onExpand?: () => void;
  /** Closes the mini player, stopping the video. */
  onClose?: () => void;
}) {
  /** The height the quality menu chose, Settings' default quality at
   * first; 0 is Auto, the screen's cap. */
  const maxHeight = signal(defaultQuality() || droppedCap());
  /** Where to go on once a new quality opens, in seconds. */
  const resume = signal(0);
  const playable = resource(
    () => [props.target, maxHeight()] as const,
    async ([target, height]): Promise<Playable> => {
      if ('playable' in target) return target.playable;
      const resolved = await YouTube.resolve(
        target.video.id,
        height,
        untracked(subtitlesOn),
      );
      useSavedSpeech(target.video.id, resolved);
      return resolved;
    },
  );
  // A stream or premiere that has not started waits behind a card and is
  // opened again at its start, else every half minute, then less often
  // (`_waitForStart`).
  const waiting = signal(false);
  let startTimer: ReturnType<typeof setTimeout> | undefined;
  let startAttempts = 0;
  effect(() => {
    const error = playable.error();
    clearTimeout(startTimer);
    if (!error) {
      if (playable()) {
        waiting.set(false);
        startAttempts = 0;
      }
      return;
    }
    const upcoming = YouTube.waitsForStart(
      error instanceof Error ? error.message : String(error),
    );
    waiting.set(upcoming);
    if (!upcoming) return;
    const starts = untracked(
      () =>
        ('video' in props.target ? props.target.video.starts : null) ?? null,
    );
    startTimer = setTimeout(
      () => playable.refetch(),
      YouTube.startWait(starts, startAttempts++, Date.now() / 1000) * 1000,
    );
  });
  cleanup(() => clearTimeout(startTimer));
  const chooseQuality = (height: number, at: number) => {
    if (height === 0) droppedCap.set(0);
    resume.set(at);
    maxHeight.set(height);
  };
  const id = () => ('video' in props.target ? props.target.video.id : '');
  /** [ready] with the subtitles 语音识别 made for the video. */
  const withSpeechOf = (ready: Playable | undefined) =>
    ready && withSpeech(id(), ready);
  // Playing another video ends the cast of this one.
  effect(() => leaveCast(id()));
  // An unfinished video opens where it stopped (Settings' "Resume from
  // last position"); where it is is remembered every few seconds.
  effect(() => {
    const opened = id();
    untracked(() =>
      resume.set(
        takeMoment(opened) ?? (resumePlayback() ? resumeAt(opened) : 0),
      ),
    );
  });
  let recorded = 0;
  const playedTo = (position: number, duration: number, playing: boolean) => {
    if ('video' in props.target) noteWatching(id(), position, duration);
    if ('video' in props.target && !incognito())
      Scrobble.observe(
        id(),
        title(),
        channel(),
        details()?.description ?? '',
        live(),
        duration,
        position,
        playing,
      );
    if (!playing) return;
    if ('video' in props.target)
      countWatching(
        channelKey(props.target.video.channelId, props.target.video.channel),
        props.target.video.channel,
      );
    if (Date.now() - recorded < RECORD_EVERY) return;
    recorded = Date.now();
    record(id(), position, duration);
  };
  cleanup(() => {
    flush();
    flushWatchTime();
    // Leaving the video adds the stay to the account's YouTube history.
    finishWatching();
  });
  const details = resource(
    () => `${id()} ${language()}`,
    async () => (id() ? YouTube.details(id(), language()) : undefined),
  );
  // The video playing is Catholic or not, for the wording of what is
  // translated of it (`playingRite`).
  effect(() => {
    const video = 'video' in props.target ? props.target.video : undefined;
    Church.watching(
      id(),
      video?.title ?? '',
      video?.channel ?? '',
      video?.channelId ?? '',
      details.loading() ? '' : (details()?.description ?? ''),
    );
  });
  // The live chat or chat replay, beside the video and as 弹幕.
  const chat = followChat(() => (details()?.chat ? id() : undefined));
  const width = signal(0);
  const title = () =>
    'video' in props.target
      ? props.target.video.title
      : (playable()?.title ?? '');
  const channel = () =>
    'video' in props.target ? props.target.video.channel : '';
  const thumbnail = () =>
    'video' in props.target ? props.target.video.thumbnail : '';
  const live = () => 'video' in props.target && props.target.video.live;
  const wide = () => width() >= WIDE && playerLayout() === 'normal';
  /** Theater mode's column beside the video, open. */
  const theaterSide = () =>
    playerLayout() === 'theater' &&
    width() >= THEATER_BESIDE &&
    theaterPanelOpen();
  const related = () => withoutAi(details()?.related ?? []);
  const upNext = (
    header?: JSX.Element,
    trailing?: JSX.Element,
    intro?: JSX.Element,
  ) => (
    <WatchPanel
      id={id()}
      related={related()}
      loading={details.loading()}
      error={details.error()}
      onOpen={props.onOpen}
      onRetry={() => details.refetch()}
      header={header}
      intro={intro}
      chat={
        details()?.chat
          ? top => (
              <ChatPanel
                feed={chat}
                video={id()}
                live={live()}
                header={top}
                onSeek={s => chat.seek.set(s)}
              />
            )
          : undefined
      }
      chatFirst={live() || theaterSide()}
      trailing={trailing}
    />
  );
  const below = () => {
    const info = (
      <VideoDetails
        title={title()}
        channel={channel()}
        details={details()}
        video={'video' in props.target ? props.target.video : undefined}
        playable={withSpeechOf(playable())}
        onSeek={s => chat.seek.set(s)}
      />
    );
    return wide() || theaterSide() ? (
      <View style={{flex: 1}}>{info}</View>
    ) : watchesLikePhone() ? (
      upNext(undefined, undefined, info)
    ) : (
      upNext(info)
    );
  };
  /** The subtitle list is a tab of the page rather than a panel over the
   * picture where the page has the tabs under or beside it. */
  const listInTab = () => watchesLikePhone() || wide() || theaterSide();

  return (
    <View
      class={
        props.mini
          ? isPhone()
            ? 'bg-card border-t border-border shadow-lg'
            : 'border border-border rounded-(--radius-lg) shadow-lg'
          : undefined
      }
      style={
        props.mini
          ? isPhone()
            ? {...MINI_BAR_PLACE, overflow: 'hidden'}
            : {
                ...MINI_PLACE,
                overflow: 'hidden',
                backgroundColor: tint('video'),
              }
          : {flex: 1, flexDirection: 'row'}
      }
      onLayout={e => !props.mini && width.set(e.bounds.size.width)}
    >
      <View style={{flex: 1}}>
        <If
          when={
            platform.os === 'windows' ||
            platform.os === 'linux' ||
            platform.os === 'android' ||
            platform.os === 'ios' ||
            platform.os === 'macos'
          }
          else={
            <Notice
              icon="warningCircle"
              title={tr('Playback failed: {0}', platform.os)}
            />
          }
        >
          <If
            when={waiting()}
            else={
              <If
                when={!playable.error()}
                else={
                  <PlayerFrame
                    mini={props.mini ?? false}
                    title={title()}
                    channel={channel()}
                    failed
                    picture={
                      <View style={{alignItems: 'center', gap: space.sm}}>
                        <Text
                          role="alert"
                          style={{
                            color: tint('on-video'),
                            fontSize: type.body,
                            textAlign: 'center',
                            maxWidth: 480,
                            paddingHorizontal: space.lg,
                          }}
                        >
                          {playbackText(playable.error())}
                        </Text>
                        <Button
                          label={tr('Retry')}
                          icon="arrowClockwise"
                          variant="secondary"
                          size="sm"
                          onPress={() => playable.refetch()}
                        />
                      </View>
                    }
                  >
                    <If when={!props.mini}>
                      <View style={{flex: 1}}>{below()}</View>
                    </If>
                  </PlayerFrame>
                }
              >
                <If
                  when={playable()}
                  else={
                    <PlayerFrame
                      mini={props.mini ?? false}
                      title={title()}
                      channel={channel()}
                      live={live()}
                      hasNext={hasNext(related())}
                      onNext={() => {
                        const next = nextVideo(related());
                        if (next) props.onOpen(next);
                      }}
                      picture={<OpeningStill thumbnail={thumbnail()} />}
                    >
                      <If when={!props.mini}>
                        <View style={{flex: 1}}>{below()}</View>
                      </If>
                    </PlayerFrame>
                  }
                >
                  {ready => (
                    <Playing
                      id={id()}
                      playable={withSpeech(id(), ready())}
                      title={title()}
                      channel={channel()}
                      channelKey={
                        'video' in props.target
                          ? channelKey(
                              props.target.video.channelId,
                              props.target.video.channel,
                            )
                          : ''
                      }
                      thumbnail={thumbnail()}
                      live={live()}
                      mini={props.mini ?? false}
                      onExpand={() => props.onExpand?.()}
                      onClose={() => props.onClose?.()}
                      below={below()}
                      listInTab={listInTab()}
                      maxHeight={maxHeight()}
                      resume={resume()}
                      onResumed={() => resume.set(0)}
                      chapters={barChapters(id(), details()?.chapters ?? [])}
                      chat={chat}
                      hasChat={details()?.chat ?? false}
                      video={
                        'video' in props.target ? props.target.video : undefined
                      }
                      likes={details()?.likes}
                      onQuality={chooseQuality}
                      onProgress={playedTo}
                      hasNext={hasNext(related())}
                      goesOn={goesOn(playOrder(), related())}
                      onNext={() => {
                        const next = nextVideo(related());
                        if (next) props.onOpen(next);
                      }}
                      onEnded={duration => {
                        record(id(), duration, duration);
                        flush();
                        if (
                          watchLaterAutoRemove() &&
                          contains(WATCH_LATER, id())
                        )
                          remove(WATCH_LATER, id());
                        // The mini player stops at the end rather than opening
                        // the watch page over the page in use.
                        if (props.mini) return;
                        const next = afterEnd(playOrder(), related());
                        if (next) props.onOpen(next);
                      }}
                    />
                  )}
                </If>
              </If>
            }
          >
            <View style={{flex: 1}}>
              <UpcomingCard
                thumbnail={thumbnail()}
                start={
                  ('video' in props.target
                    ? props.target.video.starts
                    : null) ?? undefined
                }
                onRetry={() => playable.refetch()}
              />
              <View style={{flex: 1}}>{below()}</View>
            </View>
          </If>
        </If>
      </View>
      <If
        when={
          !props.mini &&
          (wide() || theaterSide()) &&
          (showRelated() || showComments() || details()?.chat)
        }
      >
        <View
          class="border-l border-border"
          style={{width: theaterSide() ? THEATER_PANEL : SIDE_PANEL}}
        >
          {upNext(
            undefined,
            theaterSide() ? (
              <Button
                label={tr('Collapse')}
                icon="caretRight"
                iconOnly
                variant="ghost"
                size="sm"
                onPress={() => theaterPanelOpen.set(false)}
              />
            ) : undefined,
          )}
          <Dark />
        </View>
      </If>
    </View>
  );
}

/** The handle on the picture's right edge that opens the learning drawer
 * (lib/ui/learning_drawer.dart `LearningDrawerHandle`): a narrow dark tab
 * with the cap and a caret, not a button of words. */
function LearningHandle(props: {onPress: () => void}) {
  return (
    <Pressable
      look="edge"
      accessibilityLabel={tr('Learning')}
      tooltip={tr('Learning')}
      hitSlop={slopFor(space.xl + space.sm)}
      onPress={props.onPress}
      style={{
        // A narrow tab: its touch area is wider, not its drawing.
        minWidth: 0,
        alignItems: 'center',
        gap: space.xs,
        paddingHorizontal: space.xs + 2,
        paddingVertical: space.md,
        backgroundColor: tint('video', 0.65),
      }}
    >
      <Icon name="graduationCap" size={20} tone="on-video" />
      <Icon name="caretLeft" size={12} tone="on-video" />
    </Pressable>
  );
}

/** What stands in for the picture while a video opens: its thumbnail and
 * a thin moving line along the bottom, so the player looks ready at once
 * instead of showing a wait circle (lib/ui/video_box.dart
 * `NoPictureStill`). */
function OpeningStill(props: {thumbnail: string}) {
  return (
    <View
      style={{
        position: 'absolute',
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
        pointerEvents: 'none',
      }}
    >
      <If when={props.thumbnail}>
        <Image
          src={props.thumbnail}
          accessible={false}
          style={{width: '100%', height: '100%', objectFit: 'contain'}}
        />
      </If>
      <View style={{position: 'absolute', left: 0, right: 0, bottom: 0}}>
        <ProgressBar value={0} indeterminate label={tr('Loading…')} />
      </View>
    </View>
  );
}

/** The picture is framed on a wide page: a way back over it, room round
 * it and rounded corners. A phone's player spans the screen, and theater
 * mode's the page (lib/ui/pages/watch_page.dart `_page`, `_BackRow`). */
const framedNow = () =>
  !watchesLikePhone() && !tv() && playerLayout() === 'normal';

/** The 16:9 picture's size in a page of [box]: at most most of its
 * height, and [framed] with room at the sides. */
function pictureSize(
  box: {width: number; height: number},
  framed: boolean,
): {width: number; height: number} {
  const room = Math.max(0, box.width - (framed ? PICTURE_MARGIN * 2 : 0));
  const height = Math.min((room * 9) / 16, Math.max(240, box.height * 0.72));
  return {width: framed ? (height * 16) / 9 : box.width, height};
}

/** The way back over a framed picture. */
function BackRow() {
  return (
    <View
      style={{
        flexDirection: 'row',
        paddingHorizontal: PICTURE_MARGIN - space.md,
        paddingVertical: space.xs,
      }}
    >
      <Button
        label={tr('Back')}
        icon="arrowLeft"
        variant="ghost"
        onPress={() => back()}
      />
    </View>
  );
}

/** The black 16:9 frame the player's picture takes, shown while the video
 * is fetched (or [failed]) with [picture] centered in it, the player's
 * controls over it and the page's [children] under it, where they stay when
 * the player is there (`_Player._box`): the page does not move when it
 * arrives. A TV's fills the screen, as its player does. */
function PlayerFrame(props: {
  mini: boolean;
  title: string;
  channel: string;
  live?: boolean;
  failed?: boolean;
  hasNext?: boolean;
  onNext?: () => void;
  picture: JSX.Element;
  children?: JSX.Element;
}) {
  const box = signal({width: 0, height: 0});
  const framed = () => !props.mini && framedNow();
  const filled = () => !props.mini && (tv() || playerLayout() === 'fill');
  effect(() => {
    if (tv() && !props.mini) untracked(() => playerLayout.set('fill'));
  });
  const size = () => pictureSize(box(), framed());
  return (
    <View
      style={{flex: 1}}
      onLayout={e =>
        box.set({width: e.bounds.size.width, height: e.bounds.size.height})
      }
    >
      <If when={framed()}>
        <BackRow />
      </If>
      <View
        testID="picture"
        class={framed() ? 'rounded-(--radius-lg)' : ''}
        style={{
          ...(props.mini || filled()
            ? {flex: 1}
            : framed()
              ? {...size(), alignSelf: 'center', overflow: 'hidden'}
              : {height: size().height}),
          backgroundColor: tint('video'),
          alignItems: 'center',
          justifyContent: 'center',
        }}
      >
        {props.picture}
        <If when={!props.mini}>
          <WaitingBars
            title={props.title}
            channel={props.channel}
            live={props.live ?? false}
            failed={props.failed ?? false}
            hasNext={props.hasNext ?? false}
            onNext={() => props.onNext?.()}
          />
        </If>
      </View>
      <If when={!filled()}>{props.children}</If>
    </View>
  );
}

function Playing(props: {
  /** The YouTube video's id; empty for a local file. */
  id: string;
  playable: Playable;
  title: string;
  channel: string;
  /** Where the channel's speed and volume are remembered; empty for none. */
  channelKey: string;
  thumbnail: string;
  /** A livestream: silence is never skipped. */
  live: boolean;
  /** Drawn as the mini player: the picture with a few buttons. */
  mini: boolean;
  onExpand: () => void;
  onClose: () => void;
  below: JSX.Element;
  /** The subtitle list is a tab of the page: a phone's, or one with the
   * tabs beside the picture. */
  listInTab: boolean;
  /** The quality chosen, 0 for Auto. */
  maxHeight: number;
  /** Where to seek once playing, after a quality change; 0 for nowhere. */
  resume: number;
  onResumed: () => void;
  onQuality: (height: number, at: number) => void;
  /** The video is at [position] of [duration] seconds, [playing] or not. */
  onProgress: (position: number, duration: number, playing: boolean) => void;
  /** The video, [duration] seconds long, played to its end. */
  onEnded: (duration: number) => void;
  /** Opens what plays next, when there is something ([hasNext]). */
  onNext: () => void;
  hasNext: boolean;
  /** Another video follows once this one ends. */
  goesOn: boolean;
  /** The uploader's chapters, in order; none when the video has none. */
  chapters: Chapter[];
  /** The video's chat, which flies as 弹幕 when [hasChat]. */
  chat: ChatFeed;
  hasChat: boolean;
  /** The video, for the like, favorite and share buttons of a phone's
   * fullscreen; none for a local file. */
  video?: VideoSummary;
  /** Its likes, as the page writes them. */
  likes?: string | null;
}) {
  const win = currentWindow();
  let player: NativeComponentRef | undefined;
  let hideTimer: ReturnType<typeof setTimeout> | undefined;
  const state = signal<PlayerState>('loading');
  /** Whether this video showed its picture yet: until then the thumbnail
   * stands in for it, and only a later wait brings the circle. */
  const pictureFor = signal<number | null>(null);
  const pictureUp = () => pictureFor() === props.playable.source;
  const failure = signal('');
  const position = signal(0);
  const buffered = signal(0);
  const length = signal(props.playable.seconds ?? 0);
  const time = signal('0:00');
  const total = signal('0:00');
  // Settings' "Remember speed and volume per channel".
  const chosen = channelChoice(props.channelKey);
  const volume = signal(chosen?.volume ?? defaultVolume());
  const muted = signal(false);
  const speed = signal(chosen?.rate ?? defaultSpeed());
  /** The first start of this video, when Settings' speed and subtitles
   * are applied. */
  let started = false;
  const shown = signal(true);
  const overBar = signal(false);
  /** The picture's width over its height, once mpv knows it. */
  const aspect = signal(Number.NaN);
  /** The video's frames a second, 0 while unknown. */
  const fps = signal(0);
  // Settings' subtitle style reaches the playing video at once.
  effect(() => {
    subtitleLook();
    secondScale();
    untracked(() => player?.command('restyle'));
  });
  // And 音量平衡.
  const balance = () =>
    player?.command('balance', {
      strength: volumeBalance(),
      live: Boolean(props.live),
    });
  effect(() => {
    volumeBalance();
    untracked(balance);
  });
  // So do the picture adjustments and the audio delay.
  effect(() => {
    picture();
    audioDelayMs();
    audioDevice();
    warmNow();
    upscaling();
    untracked(() => player?.command('tune'));
  });
  const box = signal({width: 0, height: 0});
  /** The subtitle chosen, a place in the video's list; -1 for none. Kept
   * across a change of quality, which plays the same list anew. */
  const subtitle = signal(-1);
  /** The second subtitle's place above the first; -1 for none. */
  const secondShown = signal(-1);
  /** What SponsorBlock just skipped, shown for a moment. */
  const skipped = signal('');
  let skippedTimer: ReturnType<typeof setTimeout> | undefined;
  let subtitleShownFor = 0;
  // The second subtitle follows Settings' language for it.
  effect(() => {
    secondLanguage();
    untracked(() => {
      if (subtitleShownFor === props.playable.source) showSecond();
    });
  });

  /** The source the player last started playing, for what is set anew
   * on each start. */
  const startedFor = signal<number | null>(null);
  flyBullets({
    id: props.id,
    feed: props.chat,
    chat: () => props.hasChat,
    seconds: length,
    ready: startedFor,
    command: (name, args) => player?.command(name, args),
  });
  const danmakuOpen = signal(false);
  /** 弹幕 on or off (`PlayerShortcuts.danmaku`), said over the picture. */
  function toggleDanmaku() {
    const on = !danmaku().enabled;
    useDanmaku({enabled: on});
    say(on ? tr('Bullet chat on') : tr('Bullet chat off'));
  }
  // A replay's message pressed in the chat seeks there.
  effect(() => {
    const at = props.chat.seek();
    if (at === null) return;
    untracked(() => {
      seek(at);
      props.chat.seek.set(null);
    });
  });

  const playing = () => state() === 'playing' || state() === 'buffering';
  const toggle = () => player?.command('toggle');
  /** A live stream is further behind its newest moment than this. */
  const liveBehind = () => length() - position() > LIVE_BEHIND;
  /** Jumps a live stream to its newest moment, at normal speed, playing
   * (`goLive`): the last seconds are left alone, as libmpv at the very end
   * of a live playlist waits for segments that do not exist yet. */
  function goLive() {
    seek(length() - LIVE_EDGE);
    if (speed() !== 1) setSpeed(1);
    if (!playing()) toggle();
    showBars();
  }
  const seek = (seconds: number) =>
    player?.command('seek', {seconds: Math.max(0, seconds)});

  function showBars() {
    shown.set(true);
    if (hideTimer) clearTimeout(hideTimer);
    // Settings' "Playback controls display time"; 0 never hides them.
    if (controlsHide() === 0) return;
    hideTimer = setTimeout(() => {
      if (playing() && !overBar()) shown.set(false);
    }, controlsHide() * 1000);
  }

  // On a TV (docs/TV.md section 2) the video fills the screen, as TV
  // video apps do, and Back closes it; the remote's arrows seek and show
  // the bars while they are hidden, and OK then plays or pauses: the
  // remote waits on Play.
  let focusPlay = () => undefined as void;
  const subtitleName =
    tv() && !props.mini
      ? subtitleNames(() => props.playable.subtitles)
      : (sub: Subtitle) => sub.name || sub.language;
  effect(() => {
    if (!tv() || props.mini) return;
    untracked(() => {
      playerLayout.set('fill');
      tvArrows.set(direction => {
        if (untracked(shown)) {
          showBars();
          return false;
        }
        showBars();
        if (direction === 'left' || direction === 'right')
          seek(
            untracked(position) +
              (direction === 'left' ? -seekSeconds() : seekSeconds()),
          );
        else focusPlay();
        return true;
      });
    });
    cleanup(() => tvArrows.set(null));
    effect(() => {
      if (!shown()) untracked(focusPlay);
    });
    const first = setTimeout(() => focusPlay(), 300);
    cleanup(() => clearTimeout(first));
  });

  function setVolume(value: number) {
    volume.set(value);
    rememberChannel(props.channelKey, {volume: value});
    player?.command('volume', {value});
    if (muted() && value > 0) setMuted(false);
  }
  /** The wheel over the picture: the speed with Ctrl (Command), else
   * volume or brightness as Settings' wheel choice says. */
  function wheel(e: WheelEvent) {
    const up = e.delta.y < 0;
    if (
      e.modifiers.control ||
      (platform.os === 'macos' && e.modifiers.platform)
    ) {
      stepSpeed(up);
      return say(`${untracked(speed)}X`);
    }
    const mode = wheelGesture();
    if (mode === 'off' || e.delta.y === 0) return;
    if (
      mode === 'brightness' ||
      (mode === 'split' && e.position.x < pictureWidth() / 2)
    ) {
      const value = Math.max(-50, Math.min(50, picture()[0] + (up ? 5 : -5)));
      useAdjustment({index: 0, value});
      return say(tr('Brightness {0}', value > 0 ? `+${value}` : `${value}`));
    }
    const value = Math.max(
      0,
      Math.min(volumeMax(), volume() + (up ? volumeStep() : -volumeStep())),
    );
    setVolume(value);
    say(`${value}%`);
  }
  /** A right click on the picture, as Settings' choice says. */
  function rightClicked() {
    if (rightClick() === 'fillWindow') return fill();
    if (rightClick() !== 'back') return;
    if (win.state()?.mode === 'fullScreen') fullScreen();
    else back();
  }
  /** A middle click on the picture, as Settings' choice says. */
  function middleClicked(e: MouseEvent) {
    if (e.button !== 'middle') return;
    const choice = middleClick();
    if (choice === 'playPause') {
      toggle();
      showBars();
    } else if (choice === 'mute') {
      setMuted(!muted());
      say(muted() ? tr('Mute') : `${volume()}%`);
    } else if (choice === 'fillWindow') {
      fill();
    } else if (choice === 'pip') togglePip();
  }
  function setMuted(on: boolean) {
    muted.set(on);
    player?.command('mute', {on});
  }
  function setSubtitle(index: number) {
    subtitle.set(index);
    subtitleShownFor = props.playable.source;
    player?.command('subtitle', {source: props.playable.source, index});
    showSecond();
  }
  /** The second subtitle above the first, in Settings' language for it;
   * none while the first is hidden or would say the same. */
  function showSecond() {
    const list = props.playable.subtitles;
    const want =
      secondLanguage() === 'interface' ? language() : secondLanguage();
    const index =
      subtitle() < 0
        ? -1
        : Subtitles.second(
            list.map(s => s.language),
            list.map(s => s.kind),
            subtitle(),
            want,
          );
    secondShown.set(index);
    player?.command('second', {source: props.playable.source, index});
  }
  /** The panel's choice for the second subtitle, kept until another. */
  function setSecond(index: number) {
    secondShown.set(index);
    player?.command('second', {source: props.playable.source, index});
  }
  /** The panel's choice for the first, which leaves the second as it is. */
  function setFirst(index: number) {
    subtitle.set(index);
    subtitleShownFor = props.playable.source;
    player?.command('subtitle', {source: props.playable.source, index});
  }
  /** C: hides subtitles, or shows the last chosen (else the first). */
  let lastSubtitle = 0;
  function toggleSubtitles() {
    if (props.playable.subtitles.length === 0) return;
    if (subtitle() >= 0) {
      lastSubtitle = subtitle();
      setSubtitle(-1);
    } else {
      setSubtitle(Math.min(lastSubtitle, props.playable.subtitles.length - 1));
    }
  }
  function setSpeed(value: number) {
    speed.set(value);
    rememberChannel(props.channelKey, {rate: value});
    player?.command('speed', {value});
  }
  /** The More settings panel (lib/ui/player_controls_panel.dart) and what
   * it shows. */
  const panelOpen = signal(false);
  /** The subtitle list beside the picture (`showSubtitleList`). */
  const listOpen = signal(false);
  /** The subtitle list: in the page's Subtitles tab where it has one, else
   * over the picture. */
  function showList() {
    if (props.listInTab && !props.mini && playerLayout() !== 'fill') {
      sideTab.set('subtitles');
    } else {
      listOpen.set(true);
    }
  }
  // The Subtitles tab lists the video's subtitles while the player is here.
  effect(() => {
    if (!props.listInTab || props.mini || props.playable.subtitles.length === 0)
      return;
    subtitlesTab.set({
      of: () => ({
        id: props.id,
        source: props.playable.source,
        first: subtitle(),
        second: secondShown(),
      }),
      position,
      onSeek: s => seek(s),
      offer: () => undefined,
    });
    cleanup(() => subtitlesTab.set(null));
  });
  /** The subtitle panel (`showSubtitlePanel`) or the subtitle style
   * (`showSubtitleStylePanel`), which close beside the other panels. */
  const captionPanel = signal<'' | 'subtitles' | 'style'>('');
  const showCaptionPanel = (which: 'subtitles' | 'style') => {
    panelOpen.set(false);
    listOpen.set(false);
    danmakuOpen.set(false);
    captionPanel.set(which);
    showBars();
  };
  effect(() => {
    if (panelOpen() || listOpen() || danmakuOpen())
      untracked(() => captionPanel.set(''));
  });
  const panel = signal<PanelState>({
    pinned: false,
    audioOnly: false,
    mirrored: false,
    loopA: null,
    loopB: null,
    fit: 'contain',
    rotation: 0,
    zoom: 1,
    audioTracks: [],
    sleep: SLEEP_OFF,
    subtitleText: '',
    stats: false,
  });
  /** The statistics, asked for each second while they show. */
  const figures = signal<PlayerFigures | null>(null);
  const statsOn = computed(() => panel().stats);
  askDecodingWith(() => player?.command('stats', {}));
  cleanup(() => askDecodingWith(undefined));
  effect(() => {
    if (!statsOn()) return;
    player?.command('stats', {});
    const timer = setInterval(() => player?.command('stats', {}), STATS_EVERY);
    cleanup(() => clearInterval(timer));
  });
  const toggleStats = () => change({stats: !panel().stats});
  // With automatic quality, a video that keeps dropping frames is reopened
  // one quality lower, and later videos of this run stay at most there
  // (`_stepDownIfDropping`); the player is asked every few seconds.
  let openedAt = 0;
  const auto = () => props.maxHeight === 0 || props.maxHeight === droppedCap();
  effect(() => {
    if (!playing() || !auto() || props.mini) return;
    const timer = setInterval(() => player?.command('stats', {}), DROPS_EVERY);
    cleanup(() => clearInterval(timer));
  });
  function stepDownIfDropping(e: PlayerFigures) {
    if (!auto() || Date.now() - openedAt < SETTLE || !e.height) return;
    const lower = PictureHealth.dropping(
      e.dropped ?? 0,
      e.sourceFps ?? 0,
      e.height,
      props.playable.qualities.map(q => q.height),
    );
    if (lower === 0) return;
    droppedCap.set(lower);
    say(
      tr(
        'Frames kept dropping, so automatic quality is lowered to {0}p for this run (choose Auto again to undo)',
        lower,
      ),
    );
    props.onQuality(lower, position());
  }
  const change = (part: Partial<PanelState>) =>
    panel.set({...panel(), ...part});
  const applyPicture = () =>
    player?.command('picture', {
      mirror: panel().mirrored,
      rotate: panel().rotation,
      zoom: panel().zoom,
    });
  const applyFit = () =>
    player?.command('fit', {
      fit: panel().fit,
      boxAspect: pictureWidth() / Math.max(1, pictureHeight()),
    });
  /** Marks point A, then B, then clears (`markLoop`); B before A swaps
   * them, so the loop still runs forwards. */
  function markLoop() {
    const now = position();
    const {loopA, loopB} = panel();
    if (loopA === null || loopB !== null) {
      const clearing = loopB !== null;
      change({loopA: clearing ? null : now, loopB: null});
      player?.command('abLoop', {});
      say(
        clearing
          ? tr('A-B loop off')
          : tr('Point A {0}; press again to set point B', clock(now)),
      );
      return;
    }
    const [a, b] = now < loopA ? [now, loopA] : [loopA, now];
    if (b - a < SHORTEST_LOOP) return;
    change({loopA: a, loopB: b});
    player?.command('abLoop', {a, b});
    seek(a);
    say(tr('Looping {0} – {1}', clock(a), clock(b)));
  }
  /** The sleep timer (`setSleepTimer`): pauses after some minutes, or
   * when this video ends. */
  let sleepTimer: ReturnType<typeof setInterval> | undefined;
  function setSleep(choice: number) {
    if (sleepTimer) clearInterval(sleepTimer);
    sleepTimer = undefined;
    change({sleep: choice});
    if (choice <= 0) return;
    const at = Date.now() + choice * 60_000;
    sleepTimer = setInterval(() => {
      const left = Math.ceil((at - Date.now()) / 60_000);
      if (left > 0) return change({sleep: left});
      clearInterval(sleepTimer);
      sleepTimer = undefined;
      change({sleep: SLEEP_OFF});
      player?.command('pause', {on: true});
      say(tr('Sleep timer: playback paused'));
    }, 30_000);
  }
  cleanup(() => sleepTimer && clearInterval(sleepTimer));
  /** Saves the frame without subtitles in Pictures/Lumtub and puts it on
   * the clipboard (`captureScreenshot`). */
  async function screenshot() {
    const path = Screenshots.path(
      props.title,
      position(),
      Date.now() - new Date().getTimezoneOffset() * 60_000,
    );
    if (!path) return say(tr('Screenshot failed'));
    player?.command('screenshot', {path});
    for (let waited = 0; waited < SCREENSHOT_WAIT; waited += SCREENSHOT_POLL) {
      await new Promise(done => setTimeout(done, SCREENSHOT_POLL));
      const image = Screenshots.image(path);
      if (!image) continue;
      await Clipboard.writeImage(image).catch(() => undefined);
      return say(tr('Screenshot saved: {0}', path));
    }
    say(tr('Screenshot failed'));
  }
  function copySubtitle() {
    const text = panel().subtitleText;
    if (!text) return;
    void Clipboard.writeText(text).then(() => say(tr('Subtitle copied')));
  }
  function toggleListenOnly() {
    const on = !panel().audioOnly;
    change({audioOnly: on});
    player?.command('audioOnly', {on});
    say(
      on ? tr('Audio only; the picture is not decoded') : tr('Picture back on'),
    );
  }
  function togglePinned() {
    const on = !panel().pinned;
    change({pinned: on});
    win.set({level: on ? 'floating' : 'normal'});
    keepAboveOnKde(on);
  }
  cleanup(() => {
    if (!untracked(panel).pinned) return;
    win.set({level: 'normal'});
    keepAboveOnKde(false);
  });
  const panelActions = {
    togglePinned,
    toggleAudioOnly: toggleListenOnly,
    toggleMirror: () => (change({mirrored: !panel().mirrored}), applyPicture()),
    toggleStats,
    markLoop,
    enterMini: () => {
      panelOpen.set(false);
      if (win.state()?.mode === 'fullScreen') fullScreen();
      back();
    },
    setFit: (fit: string) => (change({fit}), applyFit()),
    setRotation: (rotation: number) => (change({rotation}), applyPicture()),
    setZoom: (zoom: number) => (change({zoom}), applyPicture()),
    openPictureSettings: () => (
      panelOpen.set(false),
      navigate({name: 'settings', category: 'picture'})
    ),
    setAudioTrack: (id: number) => player?.command('audioTrack', {id}),
    setSleep,
    openSubtitleSettings: () => showCaptionPanel('style'),
    screenshot: () => (panelOpen.set(false), void screenshot()),
    openSubtitleList: () => (panelOpen.set(false), showList()),
    copySubtitle: () => (panelOpen.set(false), copySubtitle()),
    reload: () => (
      panelOpen.set(false),
      props.onQuality(props.maxHeight, position())
    ),
    openShortcuts: () => (panelOpen.set(false), shortcutHelpOpen.set(true)),
    close: () => panelOpen.set(false),
  };
  function fill() {
    playerLayout.set(playerLayout() === 'fill' ? 'normal' : 'fill');
    if (playerLayout() !== 'fill') win.setMode('normal');
  }
  function fullScreen() {
    const on = win.state()?.mode !== 'fullScreen';
    win.setMode(on ? 'fullScreen' : 'normal');
    playerLayout.set(on ? 'fill' : 'normal');
  }
  /** The screen is locked against touches but the lock (`_locked`). */
  const locked = signal(false);
  /** The rotation is locked to the way the phone was held
   * (`_orientationLocked`). */
  const rotationLocked = signal(false);
  const fullscreenNow = () => win.state()?.mode === 'fullScreen';
  function toggleLock() {
    locked.set(!locked());
    say(locked() ? tr('Locked') : tr('Unlocked'));
    showBars();
  }
  async function toggleRotation() {
    const landscape = windowSize().width > windowSize().height;
    const on = !rotationLocked();
    rotationLocked.set(on);
    showBars();
    await Phone.lockOrientation(
      on ? (landscape ? 'landscape' : 'portrait') : '',
    );
    say(
      on
        ? landscape
          ? tr('Locked to landscape')
          : tr('Locked to portrait')
        : tr('Rotate with the phone'),
    );
  }
  // Leaving the player lets the screen rotate again.
  cleanup(() => {
    if (rotationLocked()) void Phone.lockOrientation('');
  });
  /** A phone not in full screen has the compact bar: the seek bar between
   * play and the time (`_bottomBar`); a narrow one has fewer buttons. */
  const compact = () => isPhone() && !fullscreenNow();
  const narrow = () =>
    compact() || (isPhone() && fullscreenNow() && box().width < 600);
  /** The bar's buttons' width: a finger's on a phone. */
  const bw = () => (isPhone() ? pressTarget : filling() ? 42 : 35);
  const seekBar = () => (
    <VideoSeekBar
      label={tr('Position')}
      position={position()}
      buffered={buffered()}
      length={length()}
      marks={props.chapters.map(c => c.start)}
      heat={showHeatmap() ? props.playable.heatmap : ''}
      preview={storyboardPreview(props.playable)}
      labelOf={
        props.chapters.length > 0
          ? t =>
              `${clock(t)} · ${props.chapters[chapterAt(props.chapters, t)]?.title ?? ''}`
          : undefined
      }
      onSeek={s => (seek(s), showBars())}
    />
  );
  /** A status icon on the bar: what is on besides the picture. */
  const status = (icon: IconName, label: string) => (
    <View
      accessible
      role="image"
      accessibilityLabel={label}
      style={{paddingHorizontal: space.xs}}
    >
      <Icon name={icon} size={18} fill color={tint('on-video')} />
    </View>
  );
  const playButton = () => (
    <Button
      label={playing() ? tr('Pause (Space)') : tr('Play (Space)')}
      icon={playing() ? 'pauseFill' : 'playFill'}
      iconOnly
      variant="video"
      width={isPhone() ? 48 : 42}
      iconSize={26}
      onPress={() => (toggle(), showBars())}
    />
  );
  const timeText = () => (
    <Text
      style={{
        color: tint('on-video'),
        fontSize: compact() ? type.caption : type.menu,
        fontVariant: ['tabular-nums'],
        marginLeft: compact() ? 0 : space.sm,
      }}
      class="font-mono"
    >
      {`${time()} / ${total()}`}
    </Text>
  );
  const subtitleButtons = () => (
    <If when={props.playable.subtitles.length > 0}>
      <Button
        label={tr('Subtitles')}
        icon={subtitle() >= 0 ? 'closedCaptioning' : 'subtitlesSlash'}
        iconOnly
        fill={subtitle() >= 0}
        variant="video"
        active={captionPanel() !== ''}
        width={bw()}
        iconSize={22}
        onPress={() =>
          captionPanel() === ''
            ? showCaptionPanel('subtitles')
            : captionPanel.set('')
        }
      />
      <If when={subtitle() >= 0 || secondShown() >= 0}>
        <Button
          label={tr('Subtitle list')}
          icon="textAlignLeft"
          iconOnly
          variant="video"
          active={listOpen()}
          width={bw()}
          iconSize={20}
          onPress={() => (showBars(), showList())}
        />
      </If>
    </If>
  );
  const learningButtons = (few: boolean) => (
    <If when={learningControls()}>
      <LineControls
        study={study}
        width={bw()}
        iconSize={20}
        few={few}
        looping={panel().loopB !== null}
        second={secondShown() >= 0}
        blur={blurSecondary()}
        revealed={revealed()}
        onStep={stepLine}
        onLoop={() => loopLine()}
        onReveal={() => revealed.set(!revealed())}
      />
    </If>
  );
  const fullscreenButton = () => (
    <Button
      label={
        fullscreenNow() && !compact()
          ? tr('Exit fullscreen (F)')
          : tr('Fullscreen (F)')
      }
      icon={fullscreenNow() && !compact() ? 'cornersIn' : 'cornersOut'}
      iconOnly
      variant="video"
      width={bw()}
      iconSize={24}
      onPress={fullScreen}
    />
  );
  /** The like, comments, favorites and share buttons, in the top bar of a
   * phone's fullscreen (`_countButtons`). */
  const sideButtons = () =>
    isPhone() && fullscreenNow() && props.video && box().width >= 600;

  // Settings' "Pause when minimized / play when restored", else "Audio
  // only when minimized": no picture is decoded while it cannot be seen.
  // Android's app in the background always plays only the sound, unless
  // it shows picture in picture, where it is not in the background
  // (Flutter's `setBackgroundAudioOnly`). A TV left for another app does
  // not play on behind it.
  let pausedByMinimize = false;
  let audioOnly = false;
  function hidden(on: boolean) {
    if (on && (pauseOnMinimize() || tv())) {
      if (playing()) {
        pausedByMinimize = true;
        player?.command('pause', {on: true});
      }
    } else if (on && (audioOnlyInBackground() || ANDROID)) {
      Logs.write('info', 'Picture off while Lumtub is in the background');
      audioOnly = true;
      player?.command('audioOnly', {on: true});
    } else if (!on) {
      if (pausedByMinimize) player?.command('pause', {on: false});
      if (audioOnly && !panel().audioOnly) {
        Logs.write('info', 'Picture back after the background');
        player?.command('audioOnly', {on: false});
      }
      pausedByMinimize = false;
      audioOnly = false;
    }
  }
  cleanup(win.on('modeChange', e => hidden(e.minimized)));
  effect(() => {
    if (!ANDROID) return;
    const away = lifecycle() === 'background';
    untracked(() => hidden(away));
  });
  // Android and iOS: going home while the video plays on the watch page
  // enters picture in picture, when Settings chose it (Flutter's `autoPip`).
  effect(() => {
    if (!SYSTEM_PIP) return;
    const auto = pipOnLeave() && !props.mini && playing();
    const ratio = Number.isFinite(aspect()) ? aspect() : 0;
    untracked(() => player?.command('pip', {auto, aspect: ratio}));
  });

  // Android: the screen switches to a refresh rate the video's frame rate
  // divides while it plays (Flutter's `_fitFrameRate`).
  effect(() => {
    if (!ANDROID) return;
    const want = matchFrameRate() && playing() ? fps() : 0;
    untracked(() => player?.command('frameRate', {fps: want}));
  });

  /** [action], unless Settings turned the keyboard controls off. */
  const key = (action: () => void) => () => {
    if (keyboardControls()) action();
  };
  /** The next speed of the list above or below the one now. */
  const stepSpeed = (up: boolean) => {
    const list = speeds();
    const next = up
      ? list.find(s => s > speed() + 1e-9)
      : [...list].reverse().find(s => s < speed() - 1e-9);
    if (next !== undefined) setSpeed(next);
  };
  const scaleSubtitles = (by: number) => {
    const scale = Math.round((subtitleLook().scale + by) * 10) / 10;
    if (scale >= 0.5 && scale <= 3) useSubtitleLook({scale});
  };
  // 学习: studying the video, the drawer beside it and the second subtitle.
  const study = createStudy({
    id: () => props.id,
    title: () => props.title,
    live: () => Boolean(props.live) || props.mini || !learningMode(),
    source: () => props.playable.source,
    first: subtitle,
    second: secondShown,
    chapters: () => props.chapters.map(c => c.start),
    position,
    playing,
    speed,
    volume,
    seek,
    command: (name, args) => player?.command(name, args),
    slow: rate => (speed.set(rate), player?.command('speed', {value: rate})),
  });
  // The Continue card's study goes on once the lines are read and playing.
  effect(() => {
    if (
      resumeStudy() !== props.id ||
      study.lines().length === 0 ||
      state() !== 'playing'
    )
      return;
    untracked(() => (resumeStudy.set(null), study.start({resume: true})));
  });
  const drawerOpen = signal(false);
  /** The word the drawer asks the card of. */
  const asked = signal<{sentence: string; serial: number} | undefined>(
    undefined,
  );
  const secondText = signal('');
  /** The lines on either side of the one playing, for explaining it. */
  const around = () => {
    const at = study.lineAt(0)?.index ?? -1;
    return at < 0
      ? []
      : [study.lines()[at - 1]?.text, study.lines()[at + 1]?.text].filter(
          (t): t is string => Boolean(t),
        );
  };
  let asking = 0;
  const openDrawer = (on: boolean) => {
    drawerOpen.set(on);
    if (!on) return;
    panelOpen.set(false);
    listOpen.set(false);
    danmakuOpen.set(false);
  };
  const revealed = signal(false);
  const hiding = () => study.view()?.hidden ?? false;
  const blurring = () =>
    blurSecondary() &&
    secondShown() >= 0 &&
    learningMode() &&
    !props.mini &&
    !pip();
  /** The buttons for learning a line show once the subtitles pause after each line. */
  const learningControls = () =>
    learningMode() &&
    pauseEachLine() &&
    subtitle() >= 0 &&
    !props.mini &&
    !pip();
  /** Loops [line], or the line now, or ends the loop already set (`lineLoop`). */
  function loopLine(line = study.lineAt(0)) {
    if (subtitle() < 0 && secondShown() < 0) return;
    const off = panel().loopB !== null;
    if (!line) player?.command('lineLoop', {});
    else if (off) {
      change({loopA: null, loopB: null});
      player?.command('abLoop', {});
    } else {
      change({loopA: line.start, loopB: line.end});
      player?.command('abLoop', {a: line.start, b: line.end});
      seek(line.seek);
    }
    say(off ? tr('Line loop off') : tr('Loop this line'));
  }
  /** Line by line through the subtitles, as Language Reactor's A and D;
   * 0 replays the line shown. */
  function stepLine(skip: number) {
    if (subtitle() < 0 && secondShown() < 0) return;
    const line = study.lineAt(skip);
    if (line) seek(line.seek);
    else player?.command('subSeek', {skip});
    showBars();
    say(
      skip < 0
        ? tr('Previous line')
        : skip > 0
          ? tr('Next line')
          : tr('Replay this line'),
    );
  }
  function stepChapter(forward: boolean) {
    const target = chapterStep(props.chapters, position(), forward);
    if (!target) return;
    seek(target.start);
    showBars();
    say(
      target.title || (forward ? tr('Next chapter') : tr('Previous chapter')),
    );
  }
  /** A note on the line being said, the video paused while it is written
   * (`saveNote`). */
  function saveNote() {
    if (!props.id || props.mini) return;
    const line = study.lineAt(0);
    const text = panel().subtitleText || study.lines()[line?.index ?? -1]?.text;
    const was = playing();
    if (was) player?.command('pause', {on: true});
    noteDraft.set({
      video: props.id,
      title: props.title,
      at: line?.start ?? position(),
      quote: text ?? '',
      before: study
        .lines()
        .slice(Math.max(0, (line?.index ?? 0) - 3), line?.index ?? 0)
        .map(l => l.text),
      after: study
        .lines()
        .slice((line?.index ?? -1) + 1, (line?.index ?? -1) + 5)
        .map(l => l.text),
      onDone: () => was && player?.command('pause', {on: false}),
    });
  }
  /** Pausing after each line on or off. */
  function toggleLinePause() {
    pauseEachLine.set(!pauseEachLine());
    say(
      pauseEachLine()
        ? tr('Pause after each line on')
        : tr('Pause after each line off'),
    );
  }
  // Settings' keys for each action (Controls & shortcuts).
  bindShortcuts(
    {
      playPause: key(() => (toggle(), showBars())),
      seekBack: key(() => (seek(position() - seekSeconds()), showBars())),
      seekForward: key(() => (seek(position() + seekSeconds()), showBars())),
      longSeekBack: key(
        () => (seek(position() - longSeekSeconds()), showBars()),
      ),
      longSeekForward: key(
        () => (seek(position() + longSeekSeconds()), showBars()),
      ),
      volumeUp: key(
        () => (
          setVolume(Math.min(volumeMax(), volume() + volumeStep())),
          showBars()
        ),
      ),
      volumeDown: key(
        () => (setVolume(Math.max(0, volume() - volumeStep())), showBars()),
      ),
      mute: key(() => setMuted(!muted())),
      slower: key(() => (stepSpeed(false), showBars())),
      faster: key(() => (stepSpeed(true), showBars())),
      fullscreen: key(fullScreen),
      next: key(() => props.onNext()),
      previous: key(openPrevious),
      frameBack: key(() => player?.command('frame', {back: true})),
      frameForward: key(() => player?.command('frame', {back: false})),
      start: key(() => (seek(0), showBars())),
      end: key(() =>
        props.live ? goLive() : (seek(Math.max(0, length() - 1)), showBars()),
      ),
      theater: key(() =>
        playerLayout.set(playerLayout() === 'theater' ? 'normal' : 'theater'),
      ),
      fillWindow: key(fill),
      lightsOff: key(
        () => !filling() && (lightsOff.set(!lightsOff()), showBars()),
      ),
      captions: key(() => (toggleSubtitles(), showBars())),
      captionsBigger: key(() => scaleSubtitles(0.1)),
      captionsSmaller: key(() => scaleSubtitles(-0.1)),
      screenshot: key(() => void screenshot()),
      copySubtitle: key(copySubtitle),
      miniPlayer: key(panelActions.enterMini),
      lineBack: key(() => stepLine(-1)),
      lineNext: key(() => stepLine(1)),
      lineReplay: key(() => stepLine(0)),
      lineLoop: key(() => loopLine()),
      shadow: key(() => void study.record()),
      linePause: key(toggleLinePause),
      revealTranslation: key(
        () => secondShown() >= 0 && revealed.set(!revealed()),
      ),
      saveNote: key(saveNote),
      stats: key(toggleStats),
      chapterBack: key(() => stepChapter(false)),
      chapterNext: key(() => stepChapter(true)),
      pip: togglePip,
      audioOnly: toggleListenOnly,
      danmaku: key(toggleDanmaku),
    },
    {when: 'notEditing', overFocused: 'pointer'},
  );

  const pip = () => playerLayout() === 'pip' && !props.mini;
  /** The thin progress line along the bottom while the bars are hidden. */
  const lineShown = () =>
    !shown() &&
    !props.mini &&
    !pip() &&
    length() > 0 &&
    (progressLine() === 'always' ||
      (progressLine() === 'fullscreen' && win.state()?.mode === 'fullScreen'));
  // Nothing on screen shows the position while the bars are hidden, so it
  // comes once a second then, not four times.
  effect(() => {
    const quiet = !shown() && !props.mini && !pip() && !lineShown();
    untracked(() => player?.command('progressQuiet', {on: quiet}));
  });
  /** A phone's mini player: a bar across the bottom of the window. */
  const bar = () => props.mini && isPhone();
  /** A phone's panels rise from the bottom up to the player, which stays
   * in view (`showPanel`). */
  const sheet = () => watchesLikePhone() && !filling() && !props.mini;
  const touchPlayer: TouchPlayer = {
    position,
    length,
    playing,
    volume,
    brightness: () => picture()[0],
    speed,
    fit: () => panel().fit,
    swipe: () =>
      isPhone() && playerLayout() !== 'fill' ? smallPlayerSwipe() : 'adjust',
    toggleBars: () => (shown() ? shown.set(false) : showBars()),
    toggle: () => {
      const now = !playing();
      toggle();
      return now;
    },
    seek,
    setVolume: value => setVolume(Math.min(volumeMax(), value)),
    setBrightness: value => useAdjustment({index: 0, value}),
    holdSpeed: rate => player?.command('speed', {value: rate}),
    setFit: fit => panelActions.setFit(fit),
    fullScreen,
    leave: () => back(),
  };
  const filling = () => playerLayout() === 'fill' || pip();
  usePipWindow(
    win,
    () => pip() && !SYSTEM_PIP,
    aspect,
    () => panel().pinned,
  );
  /** Picture in picture (`setPip`): out of full screen first. Android's and
   * iOS's is the system's, which says when it starts (`onPip`). */
  function togglePip() {
    if (SYSTEM_PIP) {
      const ratio = Number.isFinite(aspect()) ? aspect() : 0;
      return player?.command('enterPip', {aspect: ratio});
    }
    if (pip()) return playerLayout.set('normal');
    panelOpen.set(false);
    listOpen.set(false);
    playerLayout.set('pip');
  }
  // Settings' "Subtitles in picture in picture" and "… in the mini player".
  const subtitlesShown = () =>
    pip() ? pipSubtitles() : props.mini ? miniPlayerSubtitles() : true;
  // 学习模式: with a dictionary, the app draws the first subtitle line
  // itself (its words can be pressed) and mpv keeps only the second.
  const learningLine = () =>
    learningMode() && learningState().anyDictionary && !pip() && !props.mini;
  // The study hides the subtitles for its blind steps; 模糊翻译 has the app draw the second.
  effect(() => {
    const on = subtitlesShown() && !hiding();
    // Without libass the app draws both lines (`UiSubtitle`).
    const [main, second] = [
      on && !learningLine() && libassSubtitles(),
      on && !blurring() && libassSubtitles(),
    ];
    untracked(() => player?.command('subtitlesShown', {on, main, second}));
  });
  effect(() => {
    if (!learningMode()) sleepLearning();
  });
  // A moment after the lines are read, how much of the video the learner
  // knows, for its card in every list (`_rememberDifficulty`).
  effect(() => {
    const [video, first] = [props.id, subtitle()];
    if (
      !video ||
      first < 0 ||
      props.live ||
      props.mini ||
      !learningMode() ||
      !learningState().unlocked
    )
      return;
    const source = props.playable.source;
    const timer = setTimeout(async () => {
      const lines = await SubtitleList.lines(
        source,
        first,
        -1,
        'first',
        false,
      ).catch(() => []);
      if (
        lines.length > 0 &&
        VideoWords.read(
          video,
          lines.map(l => l.text),
        )
      )
        difficultyRevision.set(difficultyRevision() + 1);
    }, READ_AFTER);
    cleanup(() => clearTimeout(timer));
  });
  /** The picture's height: 16:9 of the page's width, at most most of the
   * window, unless it fills the window. */
  const framed = () => !props.mini && framedNow();
  const pictureHeight = () =>
    filling() || props.mini
      ? box().height
      : pictureSize(box(), framed()).height;
  const pictureWidth = () =>
    framed() ? pictureSize(box(), true).width : box().width;
  const pictureStyle = () =>
    bar()
      ? {width: ((MINI_BAR - 2) * 16) / 9, height: MINI_BAR - 2, marginTop: 2}
      : filling() || props.mini
        ? {flex: 1}
        : framed()
          ? {
              width: pictureWidth(),
              height: pictureHeight(),
              alignSelf: 'center' as const,
              overflow: 'hidden' as const,
            }
          : {height: pictureHeight()};
  // A fit that depends on the box's shape follows it.
  effect(() => {
    box();
    filling();
    if (untracked(panel).fit.startsWith('fit')) untracked(applyFit);
  });

  /** The side panels: over the player's right side, or on a phone
   * from the bottom up to the player. */
  const panels = () => (
    <>
      <If when={listOpen() && !props.mini && !pip()}>
        <SubtitleListPanel
          of={{
            id: props.id,
            source: props.playable.source,
            first: subtitle(),
            second: secondShown(),
          }}
          position={position()}
          onSeek={s => seek(s)}
          onClose={() => listOpen.set(false)}
          offer={
            props.playable.subtitles.length === 0 && props.id
              ? {
                  playable: props.playable,
                  onDone: index => subtitlesOn() && setSubtitle(index),
                }
              : undefined
          }
        />
      </If>
      <If when={captionPanel() === 'subtitles' && !props.mini && !pip()}>
        <SubtitlePanel
          subtitles={props.playable.subtitles}
          first={subtitle()}
          second={secondShown()}
          onFirst={setFirst}
          onSecond={setSecond}
          onList={() => (captionPanel.set(''), showList())}
          onStyle={() => captionPanel.set('style')}
          onClose={() => captionPanel.set('')}
        />
      </If>
      <If when={captionPanel() === 'style' && !props.mini && !pip()}>
        <SubtitleStylePanel
          onAll={() => (
            captionPanel.set(''),
            navigate({name: 'settings', category: 'subtitles'})
          )}
          onClose={() => captionPanel.set('')}
        />
      </If>
      <If when={danmakuOpen() && !props.mini && !pip()}>
        <DanmakuPanel onClose={() => danmakuOpen.set(false)} />
      </If>
      <If when={panelOpen() && !props.mini && !pip()}>
        <MorePanel
          state={panel()}
          actions={panelActions}
          onReloadWith={panelActions.reload}
        />
      </If>
    </>
  );

  return (
    <View
      style={
        bar()
          ? {flex: 1, flexDirection: 'row', alignItems: 'center'}
          : {flex: 1}
      }
      onLayout={e =>
        box.set({width: e.bounds.size.width, height: e.bounds.size.height})
      }
    >
      <If when={framed()}>
        <BackRow />
      </If>
      <View
        testID="picture"
        class={framed() ? 'rounded-(--radius-lg)' : ''}
        style={{
          ...pictureStyle(),
          backgroundColor: tint('video'),
          cursor: shown() ? 'auto' : 'none',
        }}
        onMouseMove={showBars}
        onMouseLeave={() => (playing() || pip()) && shown.set(false)}
        onWheel={e => !props.mini && !pip() && wheel(e)}
        onContextMenu={() => !props.mini && !pip() && rightClicked()}
        onMouseUp={e => !props.mini && !pip() && middleClicked(e)}
      >
        <Player
          ref={node => {
            player = node;
            const on = untracked(subtitlesShown) && !untracked(hiding);
            const [main, second] = [
              on && !untracked(learningLine) && untracked(libassSubtitles),
              on && !untracked(blurring) && untracked(libassSubtitles),
            ];
            if (!on || !main || !second)
              node.command('subtitlesShown', {on, main, second});
          }}
          onAspect={e => {
            aspect.set(e.aspect);
            fps.set(e.fps);
          }}
          onPip={e => {
            if (e.on) playerLayout.set('pip');
            else if (playerLayout() === 'pip') playerLayout.set('normal');
          }}
          onButton={e => e.button === 'next' && props.onNext()}
          hasNext={props.hasNext}
          source={props.playable.source}
          title={props.title}
          channel={props.channel}
          thumbnail={props.thumbnail}
          accessibilityLabel={props.title}
          onState={e => {
            if (e.state === 'ended' && state() !== 'ended') {
              if (
                exitFullscreenOnEnd() &&
                !props.goesOn &&
                win.state()?.mode === 'fullScreen'
              )
                fullScreen();
              if (panel().sleep === SLEEP_AFTER) {
                change({sleep: SLEEP_OFF});
                say(tr('Sleep timer: current video finished'));
              } else {
                props.onEnded(length());
              }
            }
            state.set(e.state);
            if (
              e.state === 'playing' ||
              e.state === 'paused' ||
              e.state === 'ended'
            )
              pictureFor.set(props.playable.source);
            if (
              e.state === 'playing' &&
              startedFor() !== props.playable.source
            ) {
              startedFor.set(props.playable.source);
              openedAt = Date.now();
              PictureHealth.reset();
              setTimeout(() => player?.command('stats', {}), 500);
            }
            // Settings' "Lights off while playing".
            if (
              autoLightsOff() &&
              (e.state === 'playing' || e.state === 'paused')
            )
              lightsOff.set(e.state === 'playing');
            if (e.state === 'playing' && !started) {
              started = true;
              // Settings' Autoplay off: the video opens paused on its
              // first picture.
              if (!autoPlay()) player?.command('toggle');
              if (
                !tv() &&
                autoFullscreen() &&
                win.state()?.mode !== 'fullScreen'
              )
                fullScreen();
              // Settings' SponsorBlock: the marked parts are skipped by the
              // player as it reaches them.
              if (sponsorBlock() && props.id) {
                void Extras.skipSegments(props.id, sponsorCategories()).then(
                  segments => {
                    if (segments.length > 0)
                      player?.command('skips', {segments});
                  },
                );
              }
              if (speed() !== 1) player?.command('speed', {value: speed()});
              // Settings' Skip silence, never for a livestream.
              if (skipSilence() && !props.live)
                player?.command('silence', {on: true});
              if (volumeBalance() > 0) balance();
              if (volume() !== 100)
                player?.command('volume', {value: volume()});
              if (playOrder() === 'singleCycle')
                player?.command('loop', {on: true});
              const look = panel();
              if (look.mirrored || look.rotation !== 0 || look.zoom !== 1)
                applyPicture();
              if (look.fit !== 'contain') applyFit();
              if (look.audioOnly) player?.command('audioOnly', {on: true});
              if (subtitlesOn() && subtitle() < 0) {
                const list = props.playable.subtitles;
                const want =
                  subtitleLanguage() === 'interface'
                    ? language()
                    : subtitleLanguage();
                const index = Subtitles.auto(
                  list.map(s => s.language),
                  list.map(s => s.kind),
                  want,
                  subtitleMode(),
                  // The languages understood: the interface's and the first
                  // subtitle's unless chosen (`understood`).
                  knownLanguages().length > 0
                    ? knownLanguages()
                    : [language(), want],
                );
                if (index >= 0) setSubtitle(index);
              }
            }
            if (
              e.state === 'playing' &&
              subtitle() >= 0 &&
              subtitleShownFor !== props.playable.source
            ) {
              setSubtitle(
                Math.min(subtitle(), props.playable.subtitles.length - 1),
              );
            }
            if (e.state === 'playing' && props.resume > 0) {
              seek(props.resume);
              props.onResumed();
            }
            if (e.state === 'error')
              Logs.write('error', `Playback failed ${props.id}: ${e.message}`);
            failure.set(e.message ?? '');
            if (e.state !== 'playing') shown.set(true);
            else showBars();
          }}
          onSkipped={e => {
            if (!sponsorNotice()) return;
            const name = SPONSOR_CATEGORIES.find(
              c => c.id === e.category,
            )?.name;
            skipped.set(tr('Skipped {0}', name ? tr(name) : e.category));
            if (skippedTimer) clearTimeout(skippedTimer);
            skippedTimer = setTimeout(() => skipped.set(''), SKIPPED_SHOWN);
          }}
          onTracks={e => change({audioTracks: e.audio})}
          onSubText={e => {
            // Settings' "Pause after each line": the line ended.
            if (
              pauseEachLine() &&
              !e.text &&
              untracked(panel).subtitleText &&
              playing()
            )
              toggle();
            change({subtitleText: e.text});
            // Settings' "Read subtitles aloud".
            if (speakSubtitles() && e.text) announce(e.text);
          }}
          onSecondText={e => secondText.set(e.text)}
          onLineSound={study.cut}
          onStats={e => (
            figures.set(e),
            decoding.set(e),
            stepDownIfDropping(e)
          )}
          onLoop={e => {
            if (e.a !== null && e.b !== null) change({loopA: e.a, loopB: e.b});
            else if (untracked(panel).loopB !== null)
              change({loopA: null, loopB: null});
          }}
          onProgress={e => {
            position.set(e.position);
            playingAt.set(e.position);
            buffered.set(e.buffered);
            if (e.duration > 0) length.set(e.duration);
            if (e.duration > 0)
              props.onProgress(e.position, e.duration, state() === 'playing');
            time.set(e.time);
            total.set(e.length);
            study.tick(e.position);
          }}
          style={{position: 'absolute', left: 0, top: 0, right: 0, bottom: 0}}
        />
        <If when={!pictureUp() && state() !== 'error'}>
          <OpeningStill thumbnail={props.thumbnail} />
        </If>
        <If when={!pip() && !(touchFirst && !props.mini)}>
          <View
            accessible={false}
            style={{position: 'absolute', left: 0, top: 0, right: 0, bottom: 0}}
            onPress={() => (bar() ? props.onExpand() : (toggle(), showBars()))}
          />
        </If>
        <If when={touchFirst && !props.mini && !pip() && !locked()}>
          <TouchSurface player={touchPlayer} />
        </If>
        <If when={locked() && !props.mini && !pip()}>
          <View
            accessible={false}
            style={{position: 'absolute', left: 0, top: 0, right: 0, bottom: 0}}
            onPress={showBars}
          />
        </If>
        <If
          when={
            !libassSubtitles() &&
            subtitlesShown() &&
            !hiding() &&
            !(learningLine() && blurring())
          }
        >
          <UiSubtitle
            text={learningLine() ? '' : panel().subtitleText}
            second={blurring() ? '' : secondText()}
            height={pictureHeight()}
            bars={shown()}
          />
        </If>
        <If when={learningLine() || blurring()}>
          <LearningLine
            text={hiding() ? '' : panel().subtitleText}
            second={hiding() ? '' : secondText()}
            blur={blurring()}
            words={learningLine() && !hiding()}
            revealed={revealed()}
            onRevealed={on => revealed.set(on)}
            ask={asked()}
            around={around}
            id={props.id}
            title={props.title}
            width={pictureWidth()}
            height={pictureHeight()}
            bars={shown()}
            playing={playing()}
            position={position()}
            volume={volume()}
            onToggle={toggle}
          />
        </If>
        <If
          when={
            pictureUp() && (state() === 'loading' || state() === 'buffering')
          }
        >
          <View
            style={{
              position: 'absolute',
              left: 0,
              top: 0,
              right: 0,
              bottom: 0,
              alignItems: 'center',
              justifyContent: 'center',
              pointerEvents: 'none',
            }}
          >
            <Spinner size={40} onPrimary />
          </View>
        </If>
        <If when={skipped()}>
          <View
            role="status"
            style={{
              position: 'absolute',
              left: space.md,
              top: space.md,
              borderRadius: 6,
              paddingHorizontal: space.sm,
              paddingVertical: space.xs,
              backgroundColor: SHADE(),
              pointerEvents: 'none',
            }}
          >
            <Text style={{color: tint('on-video'), fontSize: type.body}}>
              {skipped()}
            </Text>
          </View>
        </If>
        <If when={state() === 'error'}>
          <View
            style={{
              position: 'absolute',
              left: 0,
              top: 0,
              right: 0,
              bottom: 0,
              alignItems: 'center',
              justifyContent: 'center',
            }}
          >
            <Text
              role="alert"
              style={{
                color: tint('on-video'),
                fontSize: type.body,
                textAlign: 'center',
                maxWidth: 480,
              }}
            >
              {playbackText(failure())}
            </Text>
          </View>
        </If>
        <If when={lineShown()}>
          <View
            accessible={false}
            style={{
              position: 'absolute',
              left: 0,
              right: 0,
              bottom: 0,
              height: 2,
              backgroundColor: tint('on-video', 0.25),
              pointerEvents: 'none',
            }}
          >
            <View
              class="bg-primary"
              style={{
                width: `${Math.min(1, position() / length()) * 100}%`,
                height: '100%',
              }}
            />
          </View>
        </If>
        <If when={pip() && !SYSTEM_PIP}>
          <PipControls
            shown={shown()}
            title={props.title}
            playing={playing()}
            position={position()}
            buffered={buffered()}
            length={length()}
            shortSide={Math.min(box().width, box().height)}
            onToggle={() => (toggle(), showBars())}
            onSeek={s => (seek(s), showBars())}
            onLeave={togglePip}
          />
        </If>
        <If
          when={!props.mini && !pip() && !locked()}
          else={
            <If when={props.mini && !bar()}>
              <MiniControls
                shown={shown()}
                playing={playing()}
                title={props.title}
                onToggle={() => (toggle(), showBars())}
                onExpand={props.onExpand}
                onClose={props.onClose}
              />
              <MiniLine played={length() > 0 ? position() / length() : 0} />
            </If>
          }
        >
          <If
            when={!tv()}
            else={
              <TvBars
                shown={shown()}
                title={props.title}
                channel={props.channel}
                playing={playing()}
                live={props.live}
                position={position()}
                buffered={buffered()}
                length={length()}
                time={`${time()} / ${total()}`}
                marks={props.chapters.map(c => c.start)}
                hasNext={props.hasNext}
                danmaku={danmaku().enabled}
                speed={() => ({
                  title: tr('Speed'),
                  rows: speeds().map(v => ({label: `${v}X`, value: v})),
                  current: speed(),
                  onPick: setSpeed,
                })}
                quality={() => ({
                  title: tr('Quality'),
                  rows: [
                    {label: tr('Auto'), value: 0},
                    ...props.playable.qualities.map(q => ({
                      label: q.label,
                      value: q.height,
                    })),
                  ],
                  current: props.maxHeight,
                  onPick: h => props.onQuality(h, position()),
                })}
                subtitles={() => ({
                  title: tr('Subtitles'),
                  rows: [
                    {label: tr('Subtitles off'), value: -1},
                    ...props.playable.subtitles.map((sub, i) => ({
                      label: subtitleName(sub, i),
                      value: i,
                    })),
                  ],
                  current: subtitle(),
                  onPick: setSubtitle,
                })}
                onToggle={toggle}
                onNext={props.onNext}
                onSeek={s => (seek(s), showBars())}
                onDanmaku={toggleDanmaku}
                onMore={() => (
                  panelOpen.set(!panelOpen()),
                  listOpen.set(false)
                )}
                onShow={showBars}
                focusPlay={focus => (focusPlay = focus)}
              />
            }
          >
            <>
              <View
                class={moving('transition-all duration-200')}
                style={{
                  position: 'absolute',
                  left: 0,
                  right: 0,
                  top: 0,
                  opacity: shown() ? 1 : 0,
                  transform: [{translateY: shown() ? 0 : -24}],
                  backgroundImage: `linear-gradient(to top, transparent, ${SHADE()})`,
                  paddingHorizontal: space.sm,
                  paddingTop: space.xs,
                  paddingBottom: space.xl,
                  pointerEvents: 'box-none',
                }}
              >
                <View
                  style={{
                    flexDirection: 'row',
                    alignItems: 'center',
                    pointerEvents: shown() ? 'box-none' : 'none',
                  }}
                >
                  <Button
                    label={fullscreenNow() ? tr('Exit fullscreen') : tr('Back')}
                    icon="arrowLeft"
                    iconOnly
                    variant="video"
                    width={bw()}
                    iconSize={20}
                    onPress={() => (
                      showBars(),
                      fullscreenNow() ? fullScreen() : back()
                    )}
                  />
                  <If when={!isPhone() || fullscreenNow()}>
                    <Button
                      label={tr('Home')}
                      icon="house"
                      iconOnly
                      fill
                      variant="video"
                      width={bw()}
                      iconSize={20}
                      onPress={() => {
                        if (fullscreenNow()) fullScreen();
                        navigate({name: 'home'});
                      }}
                    />
                  </If>
                  <Text
                    style={{
                      flex: 1,
                      color: tint('on-video'),
                      fontSize: filling() ? type.title : type.body,
                      fontWeight: '500',
                      numberOfLines: 1,
                      paddingLeft: space.sm,
                    }}
                  >
                    {props.title}
                  </Text>
                  <If when={sideButtons() ? props.video : undefined}>
                    {video => (
                      <View
                        style={{
                          flexDirection: 'row',
                          alignItems: 'center',
                          pointerEvents: shown() ? 'auto' : 'none',
                        }}
                      >
                        <CountButton
                          label={tr('Like')}
                          icon="thumbsUp"
                          count={props.likes}
                          active={
                            account().active && ratingOf(video().id) === 'like'
                          }
                          onPress={() => (showBars(), likeFromPlayer(video()))}
                        />
                        <If when={showComments()}>
                          <CountButton
                            label={tr('Comments')}
                            icon="chatCircle"
                            onPress={() => {
                              fullScreen();
                              sideTab.set('comments');
                            }}
                          />
                        </If>
                        <CountButton
                          label={tr('Favorites')}
                          icon="heart"
                          active={contains(FAVORITES, video().id)}
                          onPress={() => (
                            showBars(),
                            toggleList(FAVORITES, video())
                          )}
                        />
                        <CountButton
                          label={tr('Share')}
                          icon="share"
                          onPress={() => {
                            showBars();
                            void shareLink(
                              `https://www.youtube.com/watch?v=${video().id}`,
                            );
                          }}
                        />
                      </View>
                    )}
                  </If>
                  <If when={panel().pinned}>
                    {status('pushPin', tr('Window pinned on top'))}
                  </If>
                  <If when={panel().audioOnly}>
                    {status('headphones', tr('Playing audio only'))}
                  </If>
                  <If when={panel().sleep !== SLEEP_OFF}>
                    {status('moonStars', tr('Sleep timer on'))}
                  </If>
                  <If when={!isPhone() && !filling()}>
                    <Button
                      label={
                        lightsOff() ? tr('Lights on (B)') : tr('Lights off (B)')
                      }
                      icon="lightbulb"
                      iconOnly
                      fill={lightsOff()}
                      variant="video"
                      active={lightsOff()}
                      width={bw()}
                      iconSize={19}
                      onPress={() => (lightsOff.set(!lightsOff()), showBars())}
                    />
                  </If>
                  <Button
                    label={tr('Cast')}
                    icon={castSession().active ? 'airplay' : 'screencast'}
                    iconOnly
                    variant="video"
                    active={castSession().active}
                    width={bw()}
                    iconSize={19}
                    onPress={() => (
                      askCast({
                        id: props.id,
                        title: props.title,
                        channel: props.channel,
                        thumbnail: props.thumbnail,
                        live: props.live,
                        position: position(),
                        source: props.playable.source,
                        subtitle: subtitle(),
                        second: secondShown(),
                        language:
                          props.playable.subtitles[
                            subtitle() < 0 ? secondShown() : subtitle()
                          ]?.language ?? '',
                        pause: () => player?.command('pause', {on: true}),
                        seek,
                      }),
                      showBars()
                    )}
                  />
                  <If when={!isPhone() || fullscreenNow()}>
                    <Button
                      label={tr('Picture in picture')}
                      icon="browsers"
                      iconOnly
                      variant="video"
                      width={bw()}
                      iconSize={19}
                      onPress={togglePip}
                    />
                  </If>
                  <Button
                    label={tr('More settings')}
                    icon="slidersHorizontal"
                    iconOnly
                    variant="video"
                    active={panelOpen()}
                    width={bw()}
                    iconSize={20}
                    onPress={() => (
                      panelOpen.set(!panelOpen()),
                      listOpen.set(false),
                      showBars()
                    )}
                  />
                </View>
              </View>
              <View
                class={moving('transition-all duration-200')}
                style={{
                  position: 'absolute',
                  left: 0,
                  right: 0,
                  bottom: 0,
                  opacity: shown() ? 1 : 0,
                  transform: [{translateY: shown() ? 0 : 24}],
                  backgroundImage: `linear-gradient(to bottom, transparent, ${SHADE()})`,
                  paddingTop: compact() ? space.md : space.lg,
                  paddingBottom: compact()
                    ? 2
                    : filling()
                      ? space.md
                      : space.sm,
                  paddingHorizontal: compact()
                    ? space.xs
                    : filling()
                      ? space.lg
                      : space.sm,
                  pointerEvents: shown() ? 'auto' : 'none',
                }}
                onMouseEnter={() => overBar.set(true)}
                onMouseLeave={() => (overBar.set(false), showBars())}
              >
                <If
                  when={compact()}
                  else={
                    <>
                      <View style={{paddingHorizontal: space.sm}}>
                        {seekBar()}
                      </View>
                      <View
                        style={{
                          flexDirection: 'row',
                          alignItems: 'center',
                          marginTop: 2,
                        }}
                      >
                        {playButton()}
                        <If when={props.hasNext}>
                          <Button
                            label={tr('Next (Shift+N)')}
                            icon="skipForward"
                            fill
                            iconOnly
                            variant="video"
                            width={bw()}
                            iconSize={22}
                            onPress={() => (showBars(), props.onNext())}
                          />
                        </If>
                        <If when={!isPhone()}>
                          <Button
                            label={
                              muted() || volume() === 0
                                ? tr('Unmute (M)')
                                : tr('Mute (M)')
                            }
                            icon={
                              muted() || volume() === 0
                                ? 'speakerSlash'
                                : volume() < 50
                                  ? 'speakerLow'
                                  : 'speakerHigh'
                            }
                            iconOnly
                            fill
                            variant="video"
                            width={bw()}
                            iconSize={22}
                            onPress={() => setMuted(!muted())}
                          />
                          <VolumeSlider
                            value={muted() ? 0 : volume()}
                            onChange={setVolume}
                          />
                        </If>
                        <View
                          style={{width: isPhone() ? space.sm : space.xs}}
                        />
                        <If when={props.live} else={timeText()}>
                          <LiveButton behind={liveBehind()} onPress={goLive} />
                        </If>
                        <If
                          when={props.chapters.length > 0}
                          else={<View style={{flex: 1}} />}
                        >
                          <View
                            style={{flex: 1, flexDirection: 'row', minWidth: 0}}
                          >
                            <ChapterMenu
                              id={props.id}
                              chapters={props.chapters}
                              position={position()}
                              onSeek={s => (seek(s), showBars())}
                            />
                          </View>
                        </If>
                        <Button
                          label={
                            danmaku().enabled
                              ? tr('Turn off bullet chat')
                              : tr('Turn on bullet chat')
                          }
                          icon={danmaku().enabled ? 'chats' : 'chatCircleSlash'}
                          iconOnly
                          fill={danmaku().enabled}
                          variant="video"
                          width={bw()}
                          iconSize={22}
                          onPress={() => (
                            useDanmaku({enabled: !danmaku().enabled}),
                            showBars()
                          )}
                        />
                        <If when={danmaku().enabled && !narrow()}>
                          <Button
                            label={tr('Bullet chat settings')}
                            icon="slidersHorizontal"
                            iconOnly
                            variant="video"
                            active={danmakuOpen()}
                            width={bw()}
                            iconSize={20}
                            onPress={() => (
                              danmakuOpen.set(!danmakuOpen()),
                              panelOpen.set(false),
                              listOpen.set(false),
                              showBars()
                            )}
                          />
                        </If>
                        {subtitleButtons()}
                        {learningButtons(narrow())}
                        <If when={!narrow()}>
                          <SpeedMenu value={speed()} onChange={setSpeed} />
                          <If when={props.playable.qualities.length > 0}>
                            <QualityMenu
                              playable={props.playable}
                              value={props.maxHeight}
                              onChange={h => props.onQuality(h, position())}
                            />
                          </If>
                        </If>
                        <If when={!filling() && !isPhone()}>
                          <If
                            when={
                              playerLayout() === 'theater' &&
                              !theaterPanelOpen() &&
                              box().width >= THEATER_BESIDE
                            }
                          >
                            <Button
                              label={tr('Expand')}
                              icon="sidebar"
                              iconOnly
                              variant="video"
                              width={bw()}
                              iconSize={20}
                              onPress={() => (
                                theaterPanelOpen.set(true),
                                showBars()
                              )}
                            />
                          </If>
                          <Button
                            label={
                              playerLayout() === 'theater'
                                ? tr('Exit theater mode (T)')
                                : tr('Theater mode (T)')
                            }
                            icon="frameCorners"
                            iconOnly
                            variant="video"
                            active={playerLayout() === 'theater'}
                            width={bw()}
                            iconSize={22}
                            onPress={() =>
                              playerLayout.set(
                                playerLayout() === 'theater'
                                  ? 'normal'
                                  : 'theater',
                              )
                            }
                          />
                        </If>
                        <If when={!touchFirst}>
                          <Button
                            label={tr('Fill the window (W)')}
                            icon="arrowsOutSimple"
                            iconOnly
                            variant="video"
                            active={filling()}
                            width={bw()}
                            iconSize={22}
                            onPress={fill}
                          />
                        </If>
                        {fullscreenButton()}
                      </View>
                    </>
                  }
                >
                  <View style={{flexDirection: 'row', alignItems: 'center'}}>
                    {playButton()}
                    <View style={{flex: 1, paddingHorizontal: space.xs + 2}}>
                      {seekBar()}
                    </View>
                    {timeText()}
                    {subtitleButtons()}
                    {learningButtons(true)}
                    {fullscreenButton()}
                  </View>
                </If>
              </View>
            </>
          </If>
        </If>
        <If
          when={
            touchFirst &&
            !tv() &&
            !props.mini &&
            !pip() &&
            (locked() || fullscreenNow() || !isPhone())
          }
        >
          <View
            style={{
              position: 'absolute',
              left: space.md,
              top: 0,
              bottom: 0,
              justifyContent: 'center',
              gap: space.md,
              opacity: shown() ? 1 : 0,
              pointerEvents: shown() ? 'box-none' : 'none',
            }}
          >
            <Button
              label={locked() ? tr('Unlock') : tr('Lock')}
              icon={locked() ? 'lock' : 'lockOpen'}
              iconOnly
              variant="video"
              active={locked()}
              onPress={toggleLock}
            />
            <If when={isPhone() && !locked()}>
              <Button
                label={
                  rotationLocked()
                    ? tr('Rotate with the phone')
                    : tr('Lock screen rotation')
                }
                icon={rotationLocked() ? 'lockSimple' : 'deviceRotate'}
                iconOnly
                variant="video"
                active={rotationLocked()}
                onPress={() => void toggleRotation()}
              />
            </If>
          </View>
        </If>
        <If when={learningMode() && !props.mini && !pip() && !props.live}>
          <StudyBar
            study={study}
            position={position()}
            width={pictureWidth()}
          />
        </If>
        <If
          when={
            learningMode() &&
            !props.mini &&
            !pip() &&
            !drawerOpen() &&
            !locked()
          }
        >
          <View
            style={{
              position: 'absolute',
              right: 0,
              top: 0,
              bottom: 0,
              justifyContent: 'center',
              opacity: shown() ? 1 : 0,
              transform: [{translateX: shown() ? 0 : 40}],
              pointerEvents: shown() ? 'box-none' : 'none',
            }}
            class={moving('transition-all duration-200')}
          >
            <LearningHandle onPress={() => (openDrawer(true), showBars())} />
          </View>
        </If>
        <If when={drawerOpen() && learningMode() && !props.mini && !pip()}>
          <View
            style={{
              position: 'absolute',
              right: space.md,
              top: space.md,
              pointerEvents: 'box-none',
            }}
          >
            <LearningDrawer
              study={study}
              id={props.id}
              live={Boolean(props.live)}
              position={position()}
              playing={playing()}
              looping={panel().loopB !== null}
              loopA={panel().loopA}
              loopB={panel().loopB}
              second={secondShown() >= 0}
              maxHeight={Math.max(240, pictureHeight() - space.md * 2)}
              onSeek={seek}
              onLoopLine={loopLine}
              onMarkLoop={markLoop}
              onClearLoop={() => (
                change({loopA: null, loopB: null}),
                player?.command('abLoop', {})
              )}
              onOpenList={() => (openDrawer(false), showList())}
              onWord={sentence => asked.set({sentence, serial: (asking += 1)})}
              onClose={() => openDrawer(false)}
            />
          </View>
        </If>
        <If when={panel().stats && !props.mini && !pip()}>
          <PlayerStats figures={figures()} top={filling() ? 64 : 52} />
        </If>
        <If when={!sheet()}>{panels()}</If>
      </View>
      <If when={bar()}>
        <MiniBar
          playing={playing()}
          title={props.title}
          channel={props.channel}
          progress={length() > 0 ? position() / length() : 0}
          onToggle={toggle}
          onExpand={props.onExpand}
          onClose={props.onClose}
        />
      </If>
      <If
        when={
          sheet() &&
          (listOpen() || danmakuOpen() || panelOpen() || captionPanel() !== '')
        }
      >
        <View
          style={{
            position: 'absolute',
            left: 0,
            right: 0,
            top: pictureHeight(),
            bottom: 0,
            zIndex: 1,
          }}
        >
          {panels()}
        </View>
      </If>
      <If when={!filling() && !props.mini}>
        <View style={{flex: 1}}>
          <CastBar seek={seek} />
          {props.below}
          <Dark />
        </View>
      </If>
    </View>
  );
}

/** The mini player's buttons over its picture (lib/ui/mini_player.dart):
 * back to the watch page, play or pause, and close. */
/** An icon that acts on the video with its count beside it, over the
 * picture (`_CountButton`). */
function CountButton(props: {
  label: string;
  icon: IconName;
  count?: string | null;
  active?: boolean;
  onPress: () => void;
}) {
  return (
    <View style={{flexDirection: 'row', alignItems: 'center'}}>
      <Button
        label={props.label}
        icon={props.icon}
        iconOnly
        fill={props.active}
        variant="video"
        active={props.active}
        iconSize={24}
        width={42}
        onPress={props.onPress}
      />
      <If when={props.count}>
        <Text
          style={{
            color: tint('on-video'),
            fontSize: type.caption,
            fontWeight: '600',
            marginLeft: -space.xs,
          }}
        >
          {props.count}
        </Text>
      </If>
    </View>
  );
}

function MiniControls(props: {
  shown: boolean;
  playing: boolean;
  title: string;
  onToggle: () => void;
  onExpand: () => void;
  onClose: () => void;
}) {
  return (
    <View
      class={moving('transition-opacity duration-200')}
      style={{
        position: 'absolute',
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
        opacity: props.shown ? 1 : 0,
        pointerEvents: props.shown ? 'auto' : 'none',
      }}
    >
      <View
        style={{
          flexDirection: 'row',
          alignItems: 'center',
          padding: space.xs,
          gap: space.xs,
          backgroundImage: `linear-gradient(to bottom, ${tint('video', 0.7)}, transparent)`,
        }}
      >
        <Text
          style={{
            color: tint('on-video'),
            fontSize: type.caption,
            fontWeight: '600',
            flex: 1,
            numberOfLines: 1,
          }}
        >
          {props.title}
        </Text>
        <Button
          label={tr('Back to the watch page')}
          icon="arrowsOutSimple"
          iconOnly
          variant="video"
          width={32}
          iconSize={18}
          onPress={props.onExpand}
        />
        <Button
          label={tr('Close the mini player and stop playback')}
          icon="x"
          iconOnly
          variant="video"
          width={32}
          iconSize={18}
          onPress={props.onClose}
        />
      </View>
      <View
        style={{
          flex: 1,
          alignItems: 'center',
          justifyContent: 'center',
          pointerEvents: 'box-none',
        }}
      >
        <Button
          label={props.playing ? tr('Pause (Space)') : tr('Play (Space)')}
          icon={props.playing ? 'pauseCircle' : 'playCircle'}
          iconOnly
          fill={!props.playing}
          variant="video"
          width={52}
          iconSize={40}
          onPress={props.onToggle}
        />
      </View>
    </View>
  );
}

/** How far the desktop mini player has played, as a 2-point line along its
 * bottom (lib/ui/mini_player.dart `_progressLine`). */
function MiniLine(props: {played: number}) {
  return (
    <View
      accessible={false}
      style={{
        position: 'absolute',
        left: 0,
        right: 0,
        bottom: 0,
        height: 2,
        backgroundColor: tint('on-video', 0.24),
        pointerEvents: 'none',
      }}
    >
      <View
        style={{
          width: `${Math.min(1, Math.max(0, props.played)) * 100}%`,
          height: '100%',
          backgroundColor: tint('primary'),
        }}
      />
    </View>
  );
}

/** A phone's mini player (lib/ui/mini_player.dart `_bar`): beside the
 * picture the title and channel, which open the watch page again, then
 * play or pause and close; how far it played as a line along the top. */
function MiniBar(props: {
  playing: boolean;
  title: string;
  channel: string;
  /** How far it played, 0 to 1. */
  progress: number;
  onToggle: () => void;
  onExpand: () => void;
  onClose: () => void;
}) {
  return (
    <>
      <View
        accessible={false}
        class="bg-primary"
        style={{
          position: 'absolute',
          left: 0,
          top: 0,
          height: 2,
          width: `${Math.min(1, Math.max(0, props.progress)) * 100}%`,
        }}
      />
      <Pressable
        look="plain"
        accessibilityLabel={props.title}
        accessibilityHint={tr('Back to the watch page')}
        style={{flex: 1, paddingLeft: space.md, justifyContent: 'center'}}
        onPress={props.onExpand}
      >
        <Text
          class="text-foreground"
          style={{fontSize: type.body, fontWeight: '500', numberOfLines: 1}}
        >
          {props.title}
        </Text>
        <If when={props.channel}>
          <Text
            class="text-muted-foreground"
            style={{fontSize: type.caption, numberOfLines: 1}}
          >
            {props.channel}
          </Text>
        </If>
      </Pressable>
      <Button
        label={props.playing ? tr('Pause (Space)') : tr('Play (Space)')}
        icon={props.playing ? 'pauseFill' : 'playFill'}
        iconOnly
        variant="ghost"
        width={48}
        iconSize={28}
        onPress={props.onToggle}
      />
      <Button
        label={tr('Close the mini player and stop playback')}
        icon="x"
        iconOnly
        variant="ghost"
        width={48}
        iconSize={24}
        onPress={props.onClose}
      />
      <View style={{width: space.xs}} />
    </>
  );
}

/** The live stream's way back to its newest moment (lib/ui/player_controls_bottom.dart
 * `_LiveButton`): a red dot while at the edge, grey and "Back to live" once
 * behind it. */
function LiveButton(props: {behind: boolean; onPress: () => void}) {
  return (
    <Pressable
      look="video"
      accessibilityLabel={tr('Jump to the newest moment (End)')}
      tooltip={tr('Jump to the newest moment (End)')}
      onPress={props.onPress}
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        gap: 6,
        paddingHorizontal: 8,
        paddingVertical: 6,
        minHeight: pressTarget,
      }}
    >
      <View
        style={{
          width: 8,
          height: 8,
          borderRadius: 4,
          backgroundColor: props.behind ? tint('on-video', 0.54) : tint('live'),
        }}
      />
      <Text
        class="text-on-video"
        style={{fontSize: type.menu, fontWeight: '600'}}
      >
        {props.behind ? tr('Back to live') : tr('Live')}
      </Text>
    </Pressable>
  );
}

/** The volume beside the mute button (lib/ui/player_controls_bottom.dart
 * `_VolumeControl`), white over the video. */
function VolumeSlider(props: {
  value: number;
  onChange: (value: number) => void;
}) {
  return (
    <View style={{width: 84, height: 20, justifyContent: 'center'}}>
      <VideoSlider
        label={tr('Player volume')}
        value={props.value}
        max={volumeMax()}
        onChange={props.onChange}
      />
    </View>
  );
}

/** The quality menu (lib/ui/player_controls_bottom.dart `_qualityMenu`):
 * Auto, then the heights the video has here; it shows the height playing. */
function QualityMenu(props: {
  playable: Playable;
  value: number;
  onChange: (height: number) => void;
}) {
  const items = () => [
    {value: '0', title: tr('Auto')},
    ...props.playable.qualities.map(q => ({
      value: String(q.height),
      title: q.label,
    })),
  ];
  const shown = () =>
    props.playable.qualities.find(q => q.height === props.playable.height)
      ?.label ??
    (props.playable.height > 0 ? `${props.playable.height}P` : tr('Auto'));
  return (
    <VideoSelect
      label={tr('Quality')}
      items={items()}
      value={String(props.value)}
      onChange={value => props.onChange(Number(value))}
      style={{minWidth: 56}}
    >
      <Text
        class="text-on-video"
        style={{fontSize: type.body, fontWeight: '600'}}
      >
        {shown()}
      </Text>
    </VideoSelect>
  );
}

/** The speed menu: "1X", "1.5X" (lib/ui/player_controls_bottom.dart `_speedMenu`). */
function SpeedMenu(props: {value: number; onChange: (value: number) => void}) {
  const label = (speed: number) => `${Number(speed.toFixed(2))}X`;
  return (
    <VideoSelect
      label={tr('Speed')}
      items={(speeds().includes(props.value)
        ? speeds()
        : [...speeds(), props.value].sort((a, b) => a - b)
      ).map(s => ({value: String(s), title: label(s)}))}
      value={String(props.value)}
      onChange={value => value && props.onChange(Number(value))}
      style={{minWidth: 44}}
    >
      <Text
        class="text-on-video"
        style={{fontSize: type.body, fontWeight: '600'}}
      >
        {label(props.value)}
      </Text>
    </VideoSelect>
  );
}
