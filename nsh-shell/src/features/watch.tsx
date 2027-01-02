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
  network,
  PanResponder,
  platform,
  resource,
  Scroll,
  screenReaderEnabled,
  signal,
  Text,
  token,
  untracked,
  View,
  type WheelEvent,
  windowSize,
  createMotion,
  type ViewRef,
  type ViewStyle,
  keymap,
} from 'nsh';
import {Application} from 'nsh/desktop';
import {currentWindow} from 'nsh/desktop';
import {
  Church,
  Downloads,
  Extras,
  Logs,
  MiniPlayer,
  Phone,
  PictureHealth,
  Playback,
  Prefetch,
  Screenshots,
  RightArrow,
  Scrobble,
  Shadow,
  SubtitleList,
  Subtitles,
  SubtitleStyle,
  VideoWindow,
  VideoWords,
  YouTube,
  type Chapter,
  type Playable,
  type SkipSegment,
  type VideoSummary,
  Queue,
} from 'lumtub-native';
import {videoRunning} from '../app/battery-note';
import {
  grow,
  pageArea,
  places,
  type Rect,
  rectOf,
  roomBeside,
  stageDuration,
  takeLaunch,
} from '../app/stage';
import {EASE_OUT_CUBIC_POINTS, EASE, TIMES} from '../app/motion';
import {lowResource} from '../app/looks';
import {keepAboveOnKde} from '../app/keep-above';
import {finishWatching, noteWatching} from '../app/account';
import {rtl, language, tr, trMessage} from '../app/l10n';
import {
  back,
  navigate,
  playerLayout,
  framedLayout,
  setTheater,
  isFullScreen,
  playing as nowPlaying,
  playingAt,
  playingLength,
  type WatchTarget,
} from '../app/nav';
import {fillFromDetails, remember} from '../app/history';
import {say} from '../app/say';
import {quit} from '../app/sync';
import {inTray, raise} from '../app/tray';
import {playbackText} from '../app/failures';
import {
  afterEnd,
  goesOn,
  hasNext,
  hasPrevious,
  nextVideo,
  openPrevious,
  replaysAfterEnd,
} from '../app/queue';
import {Panel, panelCovers} from './panel-parts';
import {PipControls, usePipWindow, useVideoShape} from './pip';
import {
  autoFullscreen,
  autoPlay,
  autoPlayUnmeteredOnly,
  exitFullscreenOnEnd,
  controlsHide,
  defaultQuality,
  meteredQuality,
  useDefaultQuality,
  useMeteredQuality,
  defaultSpeed,
  defaultVolume,
  keyboardControls,
  playOrder,
  resumePlayback,
  seekSeconds,
  longSeekSeconds,
  useSubtitleLook,
  showHeatmap,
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
  rememberSubtitle,
  secondLanguage,
  secondScale,
  subtitleLanguage,
  subtitleOriginal,
  subtitleMode,
  knownLanguages,
  libassSubtitles,
  sponsorNotice,
  subtitleLook,
  picture,
  audioDelayMs,
  audioDevice,
  skipSilence,
  strategy,
  disabledCodecs,
  dubbedAudio,
  audioQuality,
  hdr,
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
  useAdjustment,
  useSwitch,
  danmaku,
  speakSubtitles,
  blurSecondary,
  learningMode,
  pauseEachLine,
  useDanmaku,
  incognito,
  matchFrameRate,
  showDislikes,
} from '../app/preferences';
import {type ChatFeed, followChat} from '../app/chat';
import {flyBullets} from '../app/danmaku';
import {UpcomingCard} from './upcoming-card';
import {ChatPanel} from './chat';
import {leaveCast} from '../app/cast';
import {askCast, CastBar} from './cast';
import {difficultyRevision, resumeStudy} from '../app/learning-study';
import {
  askDecodingWith,
  decoding,
  noteSoftwareQuality,
  warnOfQuality,
} from '../app/decoding';
import {droppedCap} from '../app/picture-health';
import {flush, record, resumeAt, takeMoment} from '../app/progress';
import {peekNext} from '../app/queue';
import {scrollKeys, watchLists} from '../app/page-scroll';
import {videoMenuOpen} from '../ui/VideoSelect';
import {countWatching, flushWatchTime, restWatching} from '../app/watch-time';
import {learningState} from '../app/learning';
import {LearningLine} from './learning-line';
import {UiSubtitle, type LineWidth} from './ui-subtitle';
import {type Held, HeldScreen} from '../shell/HeldScreen';
import {LearningDrawer} from './learning-drawer';
import {LineControls, StudyBar} from './study-bar';
import {createStudy} from './study';
import {loadFontPacks, warmNow} from '../app/appearance';
import {
  channelChoice,
  channelKey,
  rememberChannel,
  sessionVolume,
} from '../app/channel-playback';
import {
  playerSession,
  setSleepTimer,
  sleepLeft,
  sleepPauses,
} from '../app/player-session';
import {lightsOff} from '../app/lights';
import {type LinePlayer, linePlayer} from '../app/line-player';
import {isPhone, touchFirst, watchesLikePhone} from '../app/form';
import {tv, tvArrows} from '../app/tv';
import {TvBars} from './player-tv';
import {
  LearningEdge,
  LockColumn,
  markedQuality,
  PlayerBars,
  seekSegments,
  SHADE,
} from './player-bars';
import {chapterAt} from './chapters';
import {storyboardPreview} from './storyboard';
import {WaitingBars} from './waiting-bars';
import {createFeedback} from './player-feedback';
import {type TouchPlayer, TouchSurface} from './player-touch';
import {bindShortcuts, shortcutKeys} from '../app/shortcuts';
import {shortcutHelpOpen} from './shortcut-help';
import {SideEdge, sideWidth} from './side-edge';
import {noteDraft} from './video-notes';
import {clock} from '../app/clock';
import {barChapters} from '../app/summary';
import {chapterStep} from './chapters';
import {SubtitlePanel, SubtitleStylePanel} from './subtitle-panel';
import {SkinUnderPicture, skinFrameInset} from './player-skin';
import {explaining} from './line-explanation';
import {SubtitleListPanel} from './subtitle-list';
import {
  speechShown,
  subtitlesGrown,
  useSavedSpeech,
  withSpeech,
} from '../app/speech';
import {type PlayerFigures, PlayerStats} from './player-stats';
import {contains, remove, WATCH_LATER} from '../app/playlists';
import {
  expanding,
  Guarded,
  Button,
  Icon,
  Dark,
  moving,
  Notice,
  Pressable,
  ProgressBar,
  shadowRoom,
  space,
  Spinner,
  tint,
  type,
  fingers,
  Delayed,
  motion,
  motionReduced,
  VideoSeekBar,
  smoothWheel,
} from '../ui';
import {PictureWarmth} from '../ui/PictureWarmth';
import {
  THEATER_BESIDE,
  sideTab,
  subtitlesTabShown,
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
 * `hasNext` and `hasPrevious` turn on Next and Previous of the system's
 * media controls, which come back as `button`, and `pip` tells of the
 * system's picture in picture (`player_android.rs`, `player_ios.rs`). */
const Player = nativeComponent<
  {
    source: number | null;
    title: string;
    channel: string;
    thumbnail: string;
    hasNext: boolean;
    hasPrevious: boolean;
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
    /** `at` where it goes on; empty for a live stream's newest moment. */
    reconnect: {at: string};
    /** Something to say, a message. */
    notice: {text: string};
    /** Fonts the system lacks came for a subtitle. */
    fonts: Record<string, never>;
    /** The first or second subtitle asked for is in, or never will be. */
    subtitleCame: {second: boolean};
    /** The translation shown grew. */
    subtitleGrew: Record<string, never>;
    tracks: {audio: AudioTrack[]; subtitles?: AudioTrack[]};
    subText: {text: string};
    loop: {a: number | null; b: number | null};
    stats: PlayerFigures;
    aspect: {aspect: number; fps: number};
    secondText: {text: string};
    /** The video waits for its translated subtitles, or no longer. */
    held: {on: boolean};
    lineSound: {start: number; ok: boolean};
    button: {button: string};
    pip: {on: boolean};
    direct: {on: boolean};
    square: {on: boolean};
    cantDraw: object;
  }
>('lumtub.player', {
  props: ['source', 'title', 'channel', 'thumbnail', 'hasNext', 'hasPrevious'],
  events: [
    'state',
    'progress',
    'skipped',
    'reconnect',
    'notice',
    'fonts',
    'subtitleCame',
    'subtitleGrew',
    'tracks',
    'subText',
    'loop',
    'stats',
    'aspect',
    'secondText',
    'held',
    'lineSound',
    'button',
    'pip',
    'direct',
    'cantDraw',
    'square',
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
/** How long the player's size is waited to settle before the subtitles
 * follow it, in milliseconds. */
const VIEW_SETTLES = 120;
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
/** How long, in ms, the video before plays on while another is asked for. */
const SLOW_ANSWER = 300;
/** How long after its lines are read a video's difficulty is worked out, in ms. */
const READ_AFTER = 4000;
/** The room at the sides of a framed picture (`AppStyle.pagePadding`). */
const PICTURE_MARGIN = space.xl;
/** Where the mini player sits before the page's room is known: 320 wide,
 * 16:9, in the bottom right corner (`MiniPlayer.width`, `margin`). */
const MINI_PLACE = {
  position: 'absolute',
  right: 12,
  bottom: 12,
  width: 320,
  height: 180,
} as const;
/** The card's corners (`BorderRadius.circular(8)`). It has no border: the
 * card has the picture's shape, which a border would leave stripes beside. */
const MINI_RADIUS = 8;
/** How far a pointer moves on the card before it drags it. */
const MINI_DRAG_SLOP = 8;
/** How far the mouse moves on the picture before it drags the window. */
const WINDOW_DRAG_SLOP = 4;
/** The corner the card sits in, until the app closes (`_corner`). */
const miniCorner = signal('bottomRight');
/** The shape of the video showing, width over height; 0 when unknown. */
const shownAspect = signal(0);
/** A phone's mini player: a bar across the bottom (`MiniPlayer.barHeight`). */
export const MINI_BAR = 64;
/** The picture in it, under the line of the progress. */
const MINI_BAR_PICTURE = {
  width: ((MINI_BAR - 2) * 16) / 9,
  height: MINI_BAR - 2,
  marginTop: 2,
};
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
  /** Plays on out of sight, behind Settings. */
  hidden?: boolean;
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
  const maxHeight = signal(
    Prefetch.openingHeight(
      defaultQuality(),
      meteredQuality(),
      untracked(() => network().expensive || network().constrained),
    ) || droppedCap(),
  );
  /** Where to go on once a new quality opens, in seconds. */
  const resume = signal(0);
  // Growing out of where the video showed last (app/stage.ts): the picture
  // on the watch page, the whole mini player elsewhere.
  const flight = createMotion();
  /** Held unseen for the frame it takes to measure the way. */
  const arriving = signal(false);
  const flying = signal(false);
  let pictureBox: ViewRef | undefined;
  let miniBox: ViewRef | undefined;
  /** The style of [mini]'s part of the page: the one that moves. */
  const moved = (mini: boolean): ViewStyle =>
    mini === Boolean(props.mini)
      ? {
          opacity: arriving() ? 0 : flight.style.opacity,
          transform: flight.style.transform,
        }
      : {opacity: 1, transform: []};
  const stage: Stage = {
    picture: view => (pictureBox = view),
    laid: () => {
      const mini = Boolean(props.mini);
      void rectOf(pictureBox).then(rect => {
        if (rect) places[mini ? 'mini' : 'watch'] = rect;
      });
    },
    style: () => moved(false),
    place: () => rectOf(pictureBox),
  };
  const arrive = (start: Rect, mini: boolean) => {
    const time = stageDuration();
    if (!time) return;
    arriving.set(true);
    requestAnimationFrame(async () => {
      const end = await rectOf(mini ? miniBox : pictureBox);
      arriving.set(false);
      if (!end) return;
      flying.set(true);
      void flight
        .play(grow(start, end, time))
        .then(({finished}) => finished && flying.set(false));
    });
  };
  /** A phone's bar comes in where it is (`Entrance`, scale 0.96). */
  const enter = () => {
    if (lowResource()) return;
    const still = motionReduced();
    void flight.play(
      {
        duration: still ? TIMES.quiet : motion.slow,
        easing: EASE,
        keyframes: {opacity: [0, 1], ...(still ? {} : {scale: [0.96, 1]})},
      },
      {ignoreReduceMotion: true},
    );
  };
  let wasMini: boolean | undefined;
  effect(() => {
    const mini = Boolean(props.mini);
    void ('video' in props.target ? props.target.video.id : '');
    // After the effect, which may not write signals.
    queueMicrotask(() => {
      const before = wasMini;
      wasMini = mini;
      if (before !== undefined && before !== mini) flight.reset();
      if (!mini) {
        const from = takeLaunch() ?? (before ? places.mini : undefined);
        if (from) arrive(from, false);
      } else if (before === false) {
        if (isPhone()) enter();
        else if (places.watch) arrive(places.watch, true);
      }
    });
  });
  /** The sound language chosen for one video; others follow Settings. */
  const audioPick = signal<{id: string; code: string} | undefined>(undefined);
  /** The video and what was said as it opened, not said again when it is
   * resolved anew. */
  let told = '';
  const tellOnce = (of: string, note: string) => {
    if (!note || told === of + note) return;
    told = of + note;
    say(trMessage(note));
  };
  /** The video [playable] holds the answer of: the one before while another
   * is asked for. */
  let answered = '';
  /** The same, for what follows the opening of a video. */
  const opened = signal('');
  let lastAsked = 0;
  const playable = resource(
    () => [props.target, maxHeight(), audioPick()] as const,
    async ([target, height, pick]): Promise<Playable> => {
      const asking = ++lastAsked;
      if ('playable' in target) {
        answered = '';
        return target.playable;
      }
      const resolved = await YouTube.resolve(
        target.video.id,
        height,
        untracked(subtitlesOn),
        pick?.id === target.video.id ? pick.code : null,
        !target.video.live,
      );
      // Another video was asked for meanwhile: its answer is the one that
      // counts, also when this one comes after it.
      if (asking !== lastAsked) return resolved;
      tellOnce(target.video.id, resolved.note);
      if (resolved.software && height === 0) void noteSoftwareQuality();
      useSavedSpeech(target.video.id, resolved);
      answered = target.video.id;
      opened.set(target.video.id);
      return resolved;
    },
  );
  const id = () => ('video' in props.target ? props.target.video.id : '');
  // Another strategy, codec, sound quality, dub or HDR choice opens the
  // playing video again where it is.
  const formats = computed(() =>
    [strategy(), disabledCodecs(), audioQuality(), dubbedAudio(), hdr()].join(),
  );
  let dubbedWith = untracked(dubbedAudio);
  let openedWith = untracked(formats);
  effect(() => {
    const now = formats();
    if (now === openedWith) return;
    openedWith = now;
    untracked(() => {
      const dubbed = dubbedAudio() !== dubbedWith;
      dubbedWith = dubbedAudio();
      if (!id()) return;
      resume.set(playingAt());
      // The later choice wins over a track picked for this video; without
      // the pick the video is asked for anew.
      if (dubbed && audioPick()?.id === id()) audioPick.set(undefined);
      else void playable.refetch();
    });
  });
  // The video before plays on while the next one's answer is on its way,
  // as that mostly takes a tenth of a second. A slow answer stops it, so
  // that the page does not play one video under the name of another.
  /** The video whose answer is slow. */
  const slow = signal('');
  effect(() => {
    const next = id();
    if (!playable.loading() || next === answered) return;
    const timer = setTimeout(() => slow.set(next), SLOW_ANSWER);
    cleanup(() => clearTimeout(timer));
  });
  const leaving = () =>
    playable.loading() && id() !== answered && slow() === id();
  // A stream or premiere that has not started waits behind a card and is
  // opened again at its start, else every half minute, then less often
  // (`_waitForStart`).
  const waiting = signal(false);
  /** The video that was last waited for. */
  const waitedFor = signal('');
  let startTimer: ReturnType<typeof setTimeout> | undefined;
  let startAttempts = 0;
  const startNamed = signal<number | null>(null);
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
    const said = error instanceof Error ? error.message : String(error);
    const upcoming = YouTube.waitsForStart(said);
    // The start YouTube named, for a video opened from a link or a list
    // that does not say it.
    startNamed.set(upcoming ? Number(said.split('\u001f')[1]) || null : null);
    waiting.set(upcoming);
    if (!upcoming) return;
    waitedFor.set(untracked(id));
    const starts = untracked(
      () =>
        ('video' in props.target ? props.target.video.starts : null) ??
        startNamed(),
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
    // The same height again is "Reload video".
    if (height === maxHeight()) return void playable.refetch();
    maxHeight.set(height);
    // Lowered for dropping frames, not by the viewer.
    if (height > 0 && height === droppedCap()) return;
    // Kept for the videos after it, in the setting this one opened with.
    const {expensive, constrained} = network();
    if (meteredQuality() > 0 && (expensive || constrained)) {
      if (height > 0) useMeteredQuality(height);
    } else useDefaultQuality(height);
  };
  const chooseAudio = (code: string, at: number) => {
    resume.set(at);
    audioPick.set({id: id(), code});
  };
  const targetVideo = () =>
    'video' in props.target ? props.target.video : undefined;
  /** Where the channel's speed and volume are remembered; empty for none. */
  const key = () => {
    const video = targetVideo();
    return video ? channelKey(video.channelId, video.channel) : '';
  };
  /** [ready] with the subtitles speech recognition made for the video. */
  const withSpeechOf = (ready: Playable | undefined) =>
    ready && withSpeech(id(), ready);
  // Playing another video ends the cast of this one.
  effect(() => leaveCast(id()));
  // An unfinished video opens where it stopped (Settings' "Resume from
  // last position"); where it is is remembered every few seconds.
  /** Where saved progress takes the video, until the notice says so. */
  let fromProgress = 0;
  effect(() => {
    const opened = id();
    untracked(() => {
      const moment = takeMoment(opened);
      const saved = resumePlayback() ? resumeAt(opened) : 0;
      fromProgress = moment === undefined ? saved : 0;
      resume.set(moment ?? saved);
    });
  });
  const resumed = (startOver: () => void) => {
    if (fromProgress > 0)
      say(tr('Resume from {0}', clock(fromProgress)), {
        label: tr('From the start'),
        run: startOver,
      });
    fromProgress = 0;
    resume.set(0);
  };
  let recorded = 0;
  /** The video and where it was last. */
  let last: [string, number, number] | undefined;
  const keepPlace = async () => {
    if (last) record(...last);
    await Promise.all([flushWatchTime(), flush()]);
  };
  effect(() => {
    if (lifecycle() === 'background') untracked(() => void keepPlace());
  });
  cleanup(Application.on('quit', keepPlace));
  /** How many seconds the video has played on end, and the video the next
   * one was asked for behind. */
  let steady = 0;
  let asked = '';
  const askNext = (position: number, playing: boolean, ahead: number) => {
    const step = last?.[0] === id() ? position - last[1] : 0;
    steady = playing && step >= 0 && step <= 2 ? steady + step : 0;
    // Not while this one still needs the connection for itself.
    if (steady < 10 || ahead < 10 || asked === id()) return;
    asked = id();
    const next = peekNext();
    if (next && !next.live) void Prefetch.rest(next.id);
  };
  const playedTo = (
    position: number,
    duration: number,
    playing: boolean,
    buffered: number,
  ) => {
    if (id() !== answered) return;
    // All of it there is enough, however little is left.
    const whole = duration > 0 && buffered >= duration - 1;
    askNext(position, playing, whole ? 10 : buffered - position);
    last = 'video' in props.target ? [id(), position, duration] : undefined;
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
    if (!playing) return restWatching();
    if ('video' in props.target)
      countWatching(
        channelKey(props.target.video.channelId, props.target.video.channel),
        props.target.video.channel,
      );
    if (Date.now() - recorded < RECORD_EVERY) return;
    recorded = Date.now();
    record(id(), position, duration);
    const loaded = details();
    if ('video' in props.target && loaded && !details.loading())
      fillFromDetails(id(), loaded, duration);
  };
  cleanup(() => {
    void keepPlace();
    // Leaving the video adds the stay to the account's YouTube history.
    finishWatching();
  });
  const details = resource(
    () => `${id()} ${language()}`,
    async () => (id() ? YouTube.details(id(), language()) : undefined),
  );
  // Return YouTube Dislike's estimate, asked only with Settings' switch on.
  const counted = resource(
    () => (showDislikes() ? id() : ''),
    async of => (of ? {of, votes: await Extras.votes(of)} : undefined),
  );
  const votes = () =>
    showDislikes() && counted()?.of === id() ? counted()?.votes : undefined;
  const likes = () => details()?.likes ?? votes()?.likes;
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
  // The live chat or chat replay, beside the video and as danmaku.
  // Only once the video opened: a stream or premiere that has not started
  // has none to ask for.
  const chat = followChat(() =>
    details()?.chat && opened() === id() ? id() : undefined,
  );
  const title = () =>
    'video' in props.target
      ? props.target.video.title
      : (playable()?.title ?? '');
  const channel = () =>
    'video' in props.target ? props.target.video.channel : '';
  const thumbnail = () =>
    'video' in props.target ? props.target.video.thumbnail : '';
  // A stream opened before its start is live once it began, which the list
  // it came from does not say; YouTube's answer does.
  const live = () => {
    const video = targetVideo();
    return (
      !!video &&
      (video.live ||
        waitedFor() === video.id ||
        !!playable()?.live ||
        (video.starts ?? 0) * 1000 > Date.now())
    );
  };
  const wide = () => sideBySide();
  /** Theater mode's column beside the video, open. */
  const theaterSide = () =>
    playerLayout() === 'theater' &&
    pageWidth() >= THEATER_BESIDE &&
    theaterPanelOpen();
  // With no suggestion from YouTube, or no details at all, "Up next" is a
  // search for the title (lib/app/video_details.dart `videosOr`).
  const searched = resource(
    () =>
      showRelated() &&
      !details.loading() &&
      (details.error() || details()?.related.length === 0) &&
      title()
        ? id()
        : '',
    async of =>
      of
        ? {
            of,
            videos: await YouTube.relatedByTitle(
              of,
              untracked(title),
              language(),
            ),
          }
        : undefined,
  );
  const suggested = () => {
    const own = details()?.related;
    if (own?.length) return own;
    const found = searched();
    return found?.of === id() ? found.videos : [];
  };
  // Hidden related videos are not played on to either.
  const related = () => (showRelated() ? withoutAi(suggested()) : []);
  const upNext = (
    header?: JSX.Element,
    trailing?: JSX.Element,
    intro?: JSX.Element,
  ) => (
    <Guarded>
      <WatchPanel
        id={id()}
        related={related()}
        loading={details.loading()}
        error={related().length ? undefined : details.error()}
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
                  tall={!!header}
                  onSeek={s => chat.seek.set(s)}
                />
              )
            : undefined
        }
        beside={wide() || theaterSide()}
        chatFirst={theaterSide() || (isPhone() && live())}
        trailing={trailing}
        creator={details()?.channel ?? undefined}
        onSeek={s => chat.seek.set(s)}
      />
    </Guarded>
  );
  const tabsBeside = computed(() => wide() || theaterSide());
  const phoneLike = computed(watchesLikePhone);
  // What stands under the picture is made once and handed from one of the
  // player's states to the next: made anew with each, a list read there
  // lost its place and the comments were asked for again.
  const below = (
    <View style={{flex: 1}}>
      <If when={!props.mini}>
        {() => {
          const info = (
            <VideoDetails
              title={title()}
              channel={channel()}
              details={details()}
              likes={likes()}
              dislikes={votes()?.dislikes}
              loading={details.loading()}
              video={'video' in props.target ? props.target.video : undefined}
              playable={withSpeechOf(playable())}
              onSeek={s => chat.seek.set(s)}
            />
          );
          return (
            <If
              when={tabsBeside()}
              else={
                <If when={phoneLike()} else={upNext(info)}>
                  {upNext(undefined, undefined, info)}
                </If>
              }
            >
              <Scroll
                smoothWheel={smoothWheel()}
                {...scrollKeys(watchLists)}
                style={{flex: 1}}
              >
                {info}
              </Scroll>
            </If>
          );
        }}
      </If>
    </View>
  );
  /** The subtitle list is a tab of the page rather than a panel over the
   * picture where the page has the tabs under or beside it. */
  const listInTab = () => watchesLikePhone() || wide() || theaterSide();
  /** Where a drag holds the card's corner, none while it rests in its own. */
  const dragAt = signal<{x: number; y: number} | null>(null);
  let dragFrom = {x: 0, y: 0};
  /** The card on the page: in its corner, or where a drag holds it
   * (`miniSize`, `miniPosition`). */
  const miniPlace = computed(() => {
    const area = pageArea();
    const at = dragAt();
    return at
      ? MiniPlayer.dragged(at.x, at.y, shownAspect(), area.width, area.height)
      : MiniPlayer.place(miniCorner(), shownAspect(), area.width, area.height);
  });
  /** A card let go glides into the nearest corner (`nearestMiniCorner`). */
  const settle = () => {
    if (!untracked(dragAt)) return;
    const area = untracked(pageArea);
    const held = untracked(miniPlace);
    const corner = MiniPlayer.corner(
      held.x,
      held.y,
      untracked(shownAspect),
      area.width,
      area.height,
    );
    dragAt.set(null);
    miniCorner.set(corner);
    const rest = untracked(miniPlace);
    const landed = () => requestAnimationFrame(stage.laid);
    if (motionReduced() || lowResource()) return landed();
    void flight
      .play({
        duration: motion.normal,
        easing: EASE,
        keyframes: {
          translateX: [held.x - rest.x, 0],
          translateY: [held.y - rest.y, 0],
        },
      })
      .then(landed);
  };
  // A phone's mini player swiped up opens the watch page, down closes it;
  // a computer's or tablet's card is dragged between the corners.
  // A quick swipe can reach the app as one move, which takes it and leaves
  // nothing to travel after: it is judged by the speed it was taken at.
  let takenAt = 0;
  const miniSwipe = PanResponder.create({
    onMoveShouldSetPanResponderCapture: (_, g) => {
      const takes =
        Boolean(props.mini) &&
        (isPhone()
          ? Math.abs(g.dy) > 18 && Math.abs(g.dy) > Math.abs(g.dx)
          : Math.hypot(g.dx, g.dy) > MINI_DRAG_SLOP);
      if (takes) takenAt = g.vy;
      return takes;
    },
    onPanResponderGrant: () => {
      if (isPhone()) return;
      const {x, y} = untracked(miniPlace);
      dragFrom = {x, y};
    },
    onPanResponderMove: (_, g) => {
      if (!isPhone()) dragAt.set({x: dragFrom.x + g.dx, y: dragFrom.y + g.dy});
    },
    onPanResponderRelease: (_, g) => {
      if (!isPhone()) return settle();
      const next = Phone.miniSwipe(g.dy === 0 ? takenAt : g.vy);
      if (next === 'expand') props.onExpand?.();
      else if (next === 'close') props.onClose?.();
    },
    onPanResponderTerminate: () => dragAt.set(null),
  });

  return (
    <View
      class={
        props.mini
          ? isPhone()
            ? 'bg-secondary border-t border-border shadow-lg'
            : 'shadow-lg'
          : undefined
      }
      ref={(view: ViewRef) => (miniBox = view)}
      testID={props.mini ? 'mini-player' : undefined}
      style={{
        ...(props.mini
          ? isPhone()
            ? {...MINI_BAR_PLACE, overflow: 'hidden' as const}
            : {
                ...(pageArea().width > 0
                  ? {
                      position: 'absolute' as const,
                      left: miniPlace().x,
                      top: miniPlace().y,
                      width: miniPlace().width,
                      height: miniPlace().height,
                    }
                  : MINI_PLACE),
                borderRadius: miniRadius(),
                overflow: 'hidden' as const,
                backgroundColor: tint('video'),
              }
          : {flex: 1, flexDirection: 'row' as const}),
        ...moved(true),
        ...(props.hidden ? {display: 'none' as const} : undefined),
      }}
      onLayout={e => !props.mini && pageWidth.set(e.bounds.size.width)}
      {...miniSwipe.panHandlers}
    >
      <If when={flying()}>
        <View
          testID="video-flight"
          accessible={false}
          style={{position: 'absolute', width: 1, height: 1}}
        />
      </If>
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
              failed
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
                    stage={stage}
                    onExpand={props.onExpand}
                    onClose={props.onClose}
                    mini={props.mini ?? false}
                    id={id()}
                    video={targetVideo()}
                    likes={likes()}
                    channelKey={key()}
                    title={title()}
                    channel={channel()}
                    failed
                    picture={
                      <If
                        when={!(props.mini && isPhone())}
                        else={
                          <Icon
                            name="warningCircle"
                            size={24}
                            tone="on-video"
                          />
                        }
                      >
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
                            variant="soft"
                            size="sm"
                            onPress={() => playable.refetch()}
                          />
                        </View>
                      </If>
                    }
                  >
                    <If when={!props.mini}>{below}</If>
                  </PlayerFrame>
                }
              >
                <If
                  when={playable()}
                  else={
                    <PlayerFrame
                      stage={stage}
                      onExpand={props.onExpand}
                      onClose={props.onClose}
                      mini={props.mini ?? false}
                      id={id()}
                      video={targetVideo()}
                      likes={likes()}
                      channelKey={key()}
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
                      <If when={!props.mini}>{below}</If>
                    </PlayerFrame>
                  }
                >
                  {ready => (
                    <Playing
                      stage={stage}
                      id={id()}
                      playable={withSpeech(id(), ready())}
                      title={title()}
                      channel={channel()}
                      channelKey={key()}
                      creator={details()?.channel?.name}
                      thumbnail={thumbnail()}
                      live={live()}
                      mini={props.mini ?? false}
                      onExpand={() => props.onExpand?.()}
                      onClose={() => props.onClose?.()}
                      below={below}
                      listInTab={listInTab()}
                      maxHeight={maxHeight()}
                      // A live stream goes on at its newest moment.
                      resume={live() ? 0 : resume()}
                      onResumed={resumed}
                      onRetry={at => {
                        if (at > 0) resume.set(at);
                        void playable.refetch();
                      }}
                      onReconnect={() => playable.refetch()}
                      chapters={barChapters(id(), details()?.chapters ?? [])}
                      chat={chat}
                      hasChat={details()?.chat ?? false}
                      video={targetVideo()}
                      likes={likes()}
                      onQuality={chooseQuality}
                      onAudio={chooseAudio}
                      onProgress={playedTo}
                      hasNext={hasNext(related())}
                      goesOn={goesOn(playOrder(), related())}
                      onNext={() => {
                        const next = nextVideo(related());
                        if (next) props.onOpen(next);
                      }}
                      leaving={leaving()}
                      onEnded={(duration, stay) => {
                        if (id() !== answered) return;
                        record(id(), duration, duration);
                        void flush();
                        if (
                          watchLaterAutoRemove() &&
                          contains(WATCH_LATER, id())
                        )
                          remove(WATCH_LATER, id());
                        if (stay) return;
                        const next = afterEnd(playOrder(), related());
                        if (!next) return;
                        if (!props.mini) return props.onOpen(next);
                        // The mini player goes on where it is, without
                        // opening the watch page over the page in use.
                        if (next.id !== id() && 'video' in props.target)
                          Queue.played(props.target.video);
                        remember(next);
                        nowPlaying.set({video: next});
                      }}
                    />
                  )}
                </If>
              </If>
            }
          >
            <PlayerFrame
              stage={stage}
              onExpand={props.onExpand}
              onClose={props.onClose}
              mini={props.mini ?? false}
              id={id()}
              video={targetVideo()}
              likes={likes()}
              channelKey={key()}
              title={title()}
              channel={channel()}
              failed
              picture={
                <UpcomingCard
                  thumbnail={thumbnail()}
                  start={targetVideo()?.starts ?? startNamed() ?? undefined}
                  mini={props.mini}
                  onRetry={() => playable.refetch()}
                />
              }
            >
              <If when={!props.mini}>{below}</If>
            </PlayerFrame>
          </If>
        </If>
      </View>
      <If when={!props.mini && (wide() || theaterSide())}>
        <View
          class={theaterSide() ? 'border-l border-border' : ''}
          style={
            theaterSide()
              ? {
                  width: THEATER_PANEL,
                  paddingHorizontal: space.lg,
                  paddingTop: space.xs,
                }
              : {
                  width: sideWidth(pageWidth()),
                  paddingRight: PICTURE_MARGIN,
                  paddingTop: space.sm,
                }
          }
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
          <If when={!theaterSide() && !touchFirst && !tv()}>
            <SideEdge page={pageWidth()} />
          </If>
          <Dark />
        </View>
      </If>
    </View>
  );
}

/** What stands in for the picture while a video opens: its thumbnail and
 * a thin moving line along the bottom, so the player looks ready at once
 * instead of showing a wait circle (lib/ui/video_box.dart
 * `NoPictureStill`). */
function OpeningStill(props: {thumbnail: string; still?: boolean}) {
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
        <PictureWarmth />
      </If>
      <If when={!props.still}>
        <View style={{position: 'absolute', left: 0, right: 0, bottom: 0}}>
          <ProgressBar value={0} indeterminate label={tr('Loading…')} />
        </View>
      </If>
    </View>
  );
}

/** The picture is framed on a wide page: a way back over it, room round
 * it and rounded corners. A phone's player spans the screen, and theater
 * mode's the page (lib/ui/pages/watch_page.dart `_page`, `_BackRow`). */
const framedNow = () =>
  !watchesLikePhone() && !tv() && playerLayout() === 'normal';

/** The system shows the picture as a surface of its own, which cannot have
 * round corners (HDR on Linux, `linux_hdr.rs`). */
const square = signal(false);
/** The corners of a framed picture and of the mini player. */
const framedCorners = (framed: boolean) =>
  framed && !square() ? 'rounded-(--radius-lg)' : '';
const miniRadius = () => (square() ? 0 : MINI_RADIUS);

/** How wide the study's bar is over a TV's picture. */
const STUDY_WIDTH = 640;

/** The page's width, the side panel beside it included. */
const pageWidth = signal(0);
/** A window wide enough to keep the side panel beside the video. */
const sideBySide = () => pageWidth() >= WIDE && playerLayout() === 'normal';

/** The 16:9 picture's size in a page of [box]. [framed], it has room at
 * the sides and leaves 120 of the height for what is under it
 * (`playerWidth`); else it takes at most most of the height. */
function pictureSize(
  box: {width: number; height: number},
  framed: boolean,
  inset = 0,
): {width: number; height: number} {
  // Theatre takes all of the window's height but a little.
  const most =
    playerLayout() === 'theater'
      ? Math.max(180, box.height - 8)
      : Math.max(240, box.height * 0.72);
  const width = Math.max(0, box.width - inset * 2);
  // Beside the panel the room is narrower by a margin more (`mainWidth`).
  const margins = framed ? PICTURE_MARGIN * (sideBySide() ? 3 : 2) : 0;
  const room = Math.max(0, width - margins);
  const height = Math.min(
    (room * 9) / 16,
    framed ? Math.max(180, box.height - 120) : most,
  );
  return {width: framed ? (height * 16) / 9 : width, height};
}

/** The way back over a framed picture. */
function BackRow() {
  return (
    <View
      style={{
        flexDirection: 'row',
        paddingHorizontal: PICTURE_MARGIN - space.xs,
        paddingVertical: space.xs,
      }}
    >
      <Button
        label={tr('Back')}
        icon="arrowLeft"
        variant="ghost"
        onPress={() => back()}
      />
      <Dark />
    </View>
  );
}

/** The black 16:9 frame the player's picture takes, shown while the video
 * is fetched (or [failed]) with [picture] centered in it, the player's
 * controls over it and the page's [children] under it, where they stay when
 * the player is there (`_Player._box`): the page does not move when it
 * arrives. A TV's fills the screen, as its player does. */
/** How long the video takes to move beside a panel, in milliseconds. */
const MAKE_ROOM = 220;

/** What the picture's box takes part in the way it came with. */
interface Stage {
  picture: (view: ViewRef) => void;
  laid: () => void;
  style: () => ViewStyle;
  /** Where the picture is in the window. */
  place: () => Promise<Rect | undefined>;
}

function PlayerFrame(props: {
  stage: Stage;
  mini: boolean;
  title: string;
  channel: string;
  live?: boolean;
  failed?: boolean;
  hasNext?: boolean;
  /** The video, its id, likes and channel's key, for the bars. */
  id: string;
  video?: VideoSummary;
  likes?: number | null;
  channelKey: string;
  onNext?: () => void;
  /** What the mini player's buttons do. */
  onExpand?: () => void;
  onClose?: () => void;
  picture: JSX.Element;
  children?: JSX.Element;
}) {
  const box = signal({width: 0, height: 0});
  const bar = () => props.mini && isPhone();
  const framed = () => !props.mini && framedNow();
  const filled = () => !props.mini && (tv() || playerLayout() === 'fill');
  effect(() => {
    if (tv() && !props.mini) untracked(() => playerLayout.set('fill'));
  });
  const size = () =>
    pictureSize(box(), framed(), filled() || props.mini ? 0 : skinFrameInset());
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
      <SkinUnderPicture
        on={!props.mini && !filled()}
        fill={filled() || (props.mini && !bar())}
        width={framed() ? size().width : undefined}
        title={props.title}
        channel={props.channel}
        playing={false}
        position={0}
        length={0}
        volume={100}
        onToggle={() => {}}
        onSeek={() => {}}
      >
        <View
          testID="picture"
          ref={(view: ViewRef) => props.stage.picture(view)}
          onLayout={props.stage.laid}
          class={framedCorners(framed())}
          style={{
            ...props.stage.style(),
            ...(bar()
              ? MINI_BAR_PICTURE
              : props.mini || filled()
                ? {flex: 1, overflow: 'hidden'}
                : framed()
                  ? {...size(), alignSelf: 'center', overflow: 'hidden'}
                  : {height: size().height, overflow: 'hidden'}),
            backgroundColor: tint('video'),
            alignItems: 'center',
            justifyContent: 'center',
          }}
          onPress={props.mini ? () => props.onExpand?.() : undefined}
        >
          {props.picture}
          <If
            when={!props.mini}
            else={
              <If when={!bar()}>
                <MiniControls
                  shown
                  title={props.title}
                  onExpand={() => props.onExpand?.()}
                  onClose={() => props.onClose?.()}
                />
              </If>
            }
          >
            <WaitingBars
              id={props.id}
              video={props.video}
              likes={props.likes}
              channelKey={props.channelKey}
              boxWidth={box().width}
              title={props.title}
              channel={props.channel}
              live={props.live ?? false}
              failed={props.failed ?? false}
              hasNext={props.hasNext ?? false}
              onNext={() => props.onNext?.()}
            />
          </If>
        </View>
      </SkinUnderPicture>
      <If when={bar()}>
        <MiniBar
          title={props.title}
          channel={props.channel}
          onExpand={() => props.onExpand?.()}
          onClose={() => props.onClose?.()}
        />
      </If>
      <If when={!filled()}>{props.children}</If>
    </View>
  );
}

function Playing(props: {
  stage: Stage;
  /** The YouTube video's id; empty for a local file. */
  id: string;
  playable: Playable;
  /** Another video was opened and is not there yet: this one stops. */
  leaving: boolean;
  title: string;
  channel: string;
  /** The channel the video's details name, for one opened without one. */
  creator?: string;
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
  /** It plays from where it was left; the call given goes to its start. */
  onResumed: (startOver: () => void) => void;
  /** Retry after a failure: resolve the video again and go on from `at`. */
  onRetry: (at: number) => void;
  /** The player lost the video: resolve it again. */
  onReconnect: () => void;
  onQuality: (height: number, at: number) => void;
  /** Plays the video again from `at` in the sound language `code`. */
  onAudio: (code: string, at: number) => void;
  /** The video is at [position] of [duration] seconds, [playing] or not. */
  onProgress: (
    position: number,
    duration: number,
    playing: boolean,
    buffered: number,
  ) => void;
  /** The video, [duration] seconds long, played to its end; [stay] holds
   * the next one back. */
  onEnded: (duration: number, stay: boolean) => void;
  /** Opens what plays next, when there is something ([hasNext]). */
  onNext: () => void;
  hasNext: boolean;
  /** Another video follows once this one ends. */
  goesOn: boolean;
  /** The uploader's chapters, in order; none when the video has none. */
  chapters: Chapter[];
  /** The video's chat, which flies as danmaku when [hasChat]. */
  chat: ChatFeed;
  hasChat: boolean;
  /** The video, for the like, favorite and share buttons of a phone's
   * fullscreen; none for a local file. */
  video?: VideoSummary;
  /** Its likes. */
  likes?: number | null;
}) {
  const win = currentWindow();
  let player: NativeComponentRef | undefined;
  let hideTimer: ReturnType<typeof setTimeout> | undefined;
  const state = signal<PlayerState>('loading');
  /** Whether this video showed its picture yet: until then the thumbnail
   * stands in for it, and only a later wait brings the circle. */
  const pictureFor = signal<number | null>(null);
  const pictureUp = () =>
    !props.leaving && pictureFor() === props.playable.source;
  /** Only the sound plays, so the video's still stands for the picture
   * (`noPictureOf`). */
  const soundOnly = () => panel().audioOnly || props.playable.soundOnly;
  const failure = signal('');
  const feedback = createFeedback();
  // Settings' "Lights off while playing": dark while it plays, lit once it
  // pauses, ends or fails, and applied again when the mini player opens up.
  effect(() => {
    if (props.mini || !autoLightsOff()) return;
    const now = state();
    if (!['playing', 'paused', 'ended', 'error'].includes(now)) return;
    untracked(() => lightsOff.set(now === 'playing'));
  });
  const position = signal(0);
  const buffered = signal(0);
  const length = signal(props.playable.seconds ?? 0);
  const time = signal('0:00');
  const total = signal('0:00');
  // Settings' "Remember speed and volume per channel".
  let chosen = channelChoice(props.channelKey);
  const volume = signal(chosen?.volume ?? sessionVolume() ?? defaultVolume());
  const muted = signal(false);
  const speed = signal(chosen?.rate ?? defaultSpeed());
  /** The video whose first start applied Settings' speed and subtitles:
   * the player lives on over videos, a video opened anew keeps the
   * viewer's choices. */
  let started = '';
  // The id changes before the answer for it is there: the video before
  // plays on meanwhile, so the key moves with the source.
  let keyed = {source: -1, id: '', key: ''};
  const videoKey = () => {
    const {source} = props.playable;
    if (source !== keyed.source) {
      const id = props.id;
      keyed = {source, id, key: id || `${source}`};
    }
    return keyed.key;
  };
  /** The video of the source the player holds; empty for a local file. */
  const sourceId = () => (videoKey(), keyed.id);
  const shown = signal(true);
  /** The progress as the bars draw it. It stands still while they are
   * hidden: each tick would lay their views out again behind the picture,
   * about twenty of them, for nothing anyone sees. */
  let drawnLast = {position: 0, buffered: 0, time: '0:00', total: '0:00'};
  const drawn = computed(() => {
    if (shown())
      drawnLast = {
        position: position(),
        buffered: buffered(),
        time: time(),
        total: total(),
      };
    return drawnLast;
  });
  const overBar = signal(false);
  const barFocused = signal(false);
  const volumeOpen = signal(false);
  /** The last press on the picture was a finger's or a pen's (`_touched`). */
  const touched = signal(false);
  /** Touch gestures: on phones, and after a finger or pen on a computer's
   * touch screen. */
  const fingered = () => touchFirst || (!tv() && touched());
  /** The picture's width over its height, once mpv knows it. */
  const aspect = signal(Number.NaN);
  /** The video's frames a second, 0 while unknown. */
  const fps = signal(0);
  /** iOS's picture in picture shows: the page stays as it is under it. */
  const systemPip = signal(false);
  // Settings' subtitle style reaches the playing video at once.
  effect(() => {
    subtitleLook();
    secondScale();
    untracked(() => player?.command('restyle'));
  });
  // And volume balance.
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
  /** The parts SponsorBlock marked in the video [of], for the seek bar. */
  const marked = signal<{of: string; parts: SkipSegment[]}>({
    of: '',
    parts: [],
  });
  let skippedTimer: ReturnType<typeof setTimeout> | undefined;
  /** The first figures, asked for a moment after a source starts. */
  let firstStats: ReturnType<typeof setTimeout> | undefined;
  cleanup(() => {
    clearTimeout(hideTimer);
    clearTimeout(skippedTimer);
    clearTimeout(firstStats);
  });
  /** Settings' SponsorBlock: asks which parts are marked; the player skips
   * them as it reaches them and the seek bar draws them. */
  function loadSkips() {
    const of = props.id;
    if (!of) return;
    const known = marked();
    if (known.of === of) {
      if (known.parts.length > 0)
        player?.command('skips', {segments: known.parts});
      return;
    }
    void Extras.skipSegments(of, sponsorCategories()).then(segments => {
      if (of !== props.id || !sponsorBlock()) return;
      marked.set({of, parts: segments});
      if (segments.length > 0) player?.command('skips', {segments});
    });
  }
  // Turned on or off while the video plays (More settings): it holds at
  // once, as the Flutter app's does.
  effect(() => {
    const on = sponsorBlock();
    sponsorCategories();
    untracked(() => {
      if (started !== videoKey()) return;
      marked.set({of: '', parts: []});
      player?.command('skips', {segments: []});
      if (on) loadSkips();
    });
  });
  // So do Skip silence and "Single loop".
  // Computed, for an opened answer that changes nothing of it says so again.
  const skipsSilence = computed(() => skipSilence() && !props.live);
  effect(() => {
    const on = skipsSilence();
    untracked(() => {
      if (started === videoKey()) player?.command('silence', {on});
    });
  });
  effect(() => {
    const on = playOrder() === 'singleCycle';
    untracked(() => {
      if (started === videoKey()) player?.command('loop', {on});
    });
  });
  let subtitleShownFor = 0;
  /** The second language the panel's last pick left (`setSecond`). */
  let pickedSecond: string | undefined;
  // The second subtitle follows Settings' language for it.
  effect(() => {
    const want = secondLanguage();
    if (want === pickedSecond) return;
    pickedSecond = undefined;
    untracked(() => {
      if (subtitleShownFor === props.playable.source) showSecond();
    });
  });

  /** The source the player last started playing, for what is set anew
   * on each start. */
  const startedFor = signal<number | null>(null);
  flyBullets({
    id: sourceId,
    feed: props.chat,
    chat: () => props.hasChat,
    // The new source's length: [length] may still be the video's before.
    seconds: () => props.playable.seconds ?? length(),
    ready: startedFor,
    command: (name, args) => player?.command(name, args),
  });
  /** Danmaku on or off (`PlayerShortcuts.danmaku`), said over the picture. */
  function toggleDanmaku() {
    const on = !danmaku().enabled;
    useDanmaku({enabled: on});
    if (on) feedback.show('chats', tr('Bullet chat on'), true);
    else feedback.show('chatCircleSlash', tr('Bullet chat off'));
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
  effect(() => videoRunning.set(playing()));
  cleanup(() => videoRunning.set(false));
  /** Plays the video again after a failure. A local file has nothing to
   * resolve: the player opens it anew. */
  function retry() {
    // The message goes at once; the player says what comes of it.
    state.set('loading');
    failure.set('');
    props.onRetry(position());
    if (!props.id) player?.command('reload', {source: props.playable.source});
  }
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
  /** Goes [seconds] on from where it is, back when negative. */
  function seekBy(seconds: number) {
    player?.command('seekBy', {seconds});
    if (seconds < 0) feedback.show('rewindFill', tr('Back {0} s', -seconds));
    else feedback.show('fastForward', tr('Forward {0} s', seconds), true);
  }
  /** To the start, or to the [end]: a live stream's newest moment. */
  function jumpTo(end: boolean) {
    if (end && props.live) {
      goLive();
      return feedback.show('caretLineRight', tr('Live'));
    }
    seek(end ? length() - 1 : 0);
    if (end) feedback.show('caretLineRight', tr('End'));
    else feedback.show('caretLineLeft', tr('Start'));
  }
  /** One frame on or [back], only while paused, as on YouTube. */
  function stepFrame(back: boolean) {
    if (playing()) return;
    player?.command('frame', {back});
    if (back) feedback.show('skipBackFill', tr('Previous frame'));
    else feedback.show('skipForward', tr('Next frame'), true);
  }

  function showBars() {
    shown.set(true);
    if (hideTimer) clearTimeout(hideTimer);
    // Settings' "Playback controls display time"; 0 never hides them.
    // Picture in picture's are always up for three seconds, and so are a
    // mini player's card's, paused or not.
    const small = playerLayout() === 'pip' && !props.mini;
    const card = miniCard();
    const seconds = small || card ? 3 : controlsHide();
    if (seconds === 0) return;
    hideTimer = setTimeout(() => {
      // A screen reader finds buttons by moving through them: bars that
      // slip away under it leave nothing to find.
      if (screenReaderEnabled()) return;
      if (card) return shown.set(false);
      // Nor under an open panel.
      if (
        (playing() || small) &&
        !overBar() &&
        !barFocused() &&
        !volumeOpen() &&
        !videoMenuOpen() &&
        !beside()
      )
        shown.set(false);
    }, seconds * 1000);
  }

  /** The mini player as a card in a corner, on a computer or a tablet. */
  function miniCard() {
    return props.mini && !isPhone() && !tv();
  }
  // Its buttons show as it arrives, then while the pointer moves over it.
  effect(() => {
    miniCard();
    untracked(showBars);
  });

  // On a TV (docs/TV.md section 2) the video fills the screen, as TV
  // video apps do, and Back closes it; the remote's arrows seek and show
  // the bars while they are hidden, and OK then plays or pauses: the
  // remote waits on Play.
  let focusPlay = () => undefined as void;
  let focusLock = () => undefined as void;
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
          seekBy(direction === 'left' ? -seekSeconds() : seekSeconds());
        else if (untracked(locked)) focusLock();
        else focusPlay();
        return true;
      });
    });
    cleanup(() => tvArrows.set(null));
    effect(() => {
      if (!shown()) untracked(() => (locked() ? focusLock() : focusPlay()));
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
      return stepSpeed(up, 'X');
    }
    const mode = wheelGesture();
    if (mode === 'off' || e.delta.y === 0) return;
    if (
      mode === 'brightness' ||
      (mode === 'split' && e.position.x < pictureWidth() / 2)
    ) {
      const value = Math.max(-50, Math.min(50, picture()[0] + (up ? 5 : -5)));
      useAdjustment({index: 0, value});
      return feedback.show(
        value < 0 ? 'sunDim' : 'sun',
        tr('Brightness {0}', value > 0 ? `+${value}` : `${value}`),
      );
    }
    stepVolume(up);
  }
  /** One step of Settings' size louder or quieter. */
  function stepVolume(up: boolean) {
    const value = volume() + (up ? volumeStep() : -volumeStep());
    setVolume(Math.max(0, Math.min(volumeMax(), value)));
    showVolume();
  }
  function showVolume() {
    const silent = muted() || volume() === 0;
    feedback.show(
      silent ? 'speakerSlash' : 'speakerHigh',
      muted() ? tr('Mute') : `${volume()}%`,
      !silent,
    );
  }
  /** A right click on the picture, as Settings' choice says. */
  function rightClicked() {
    if (rightClick() === 'fillWindow') return fill();
    if (rightClick() !== 'back') return;
    if (fullscreenNow()) fullScreen();
    else if (playerLayout() === 'fill') fill();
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
      showVolume();
    } else if (choice === 'fillWindow') {
      fill();
    } else if (choice === 'pip') togglePip();
  }
  function setMuted(on: boolean) {
    muted.set(on);
    player?.command('mute', {on});
  }
  /** The video waits on its first picture for its translated subtitles. */
  const waitsForSubtitles = signal(false);
  /** The language and kind of the subtitle shown: a video opened again may
   * list them in another order. */
  let shownTrack: {language: string; kind: string} | undefined;
  const keepTrack = (index: number) => {
    shownTrack = props.playable.subtitles[index];
  };
  const trackAgain = () => {
    const list = props.playable.subtitles;
    const at = list.findIndex(
      s => s.language === shownTrack?.language && s.kind === shownTrack?.kind,
    );
    return at >= 0 ? at : Math.min(subtitle(), list.length - 1);
  };
  /** Shows subtitle [index], or none; a video that just [opens] waits for
   * a translation. */
  function setSubtitle(index: number, opens = false) {
    keepTrack(index);
    subtitle.set(index);
    subtitleShownFor = props.playable.source;
    player?.command('subtitle', {source: props.playable.source, index, opens});
    showSecond(opens);
  }
  /** The second subtitle above the first, in Settings' language for it;
   * none while the first is hidden or would say the same. */
  function showSecond(opens = false) {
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
    player?.command('second', {source: props.playable.source, index, opens});
  }
  /** The panel's choice for the second subtitle, kept until another. */
  function setSecond(index: number, swapped = false) {
    loadingTracks.set({...loadingTracks(), second: index});
    secondShown.set(index);
    player?.command('second', {source: props.playable.source, index});
    if (!swapped)
      rememberSubtitle(props.playable.subtitles, false, index, language());
    // The setting it left must not move this video's pick.
    pickedSecond = secondLanguage();
  }
  /** The panel's choice for the first, which leaves the second as it is. */
  function setFirst(index: number, swapped = false) {
    loadingTracks.set({...loadingTracks(), first: index});
    keepTrack(index);
    subtitle.set(index);
    subtitleShownFor = props.playable.source;
    player?.command('subtitle', {source: props.playable.source, index});
    if (!swapped)
      rememberSubtitle(props.playable.subtitles, true, index, language());
    // A translated second one is made from the first: again from this one.
    const second = secondShown();
    if (index >= 0 && second >= 0 && second !== index) {
      if (props.playable.subtitles[second]?.kind === 'translated') {
        const source = props.playable.source;
        player?.command('second', {source, index: second});
      }
    }
  }
  /** The subtitles the panel asked for that are not in yet; -1 for none. */
  const loadingTracks = signal({first: -1, second: -1});
  // A subtitle recognized from the summary dialog shows like any other.
  effect(() => {
    const made = speechShown();
    if (!made || made.id !== props.id) return;
    if (made.index >= props.playable.subtitles.length) return;
    speechShown.set(null);
    untracked(() => {
      if (subtitlesOn()) setSubtitle(made.index);
    });
  });
  /** C: hides subtitles, or shows the last chosen (else the first). */
  let lastSubtitle = -1;
  function toggleSubtitles() {
    const list = props.playable.subtitles;
    if (list.length === 0) return;
    if (subtitle() >= 0) {
      lastSubtitle = subtitle();
      setSubtitle(-1);
      feedback.show('subtitlesSlash', tr('Subtitles off'));
    } else {
      // The one shown before, else the video's own language, else the
      // viewer's.
      const tags = list.map(s => s.language);
      const kinds = list.map(s => s.kind);
      let index = lastSubtitle;
      if (index < 0 || index >= list.length)
        index = Subtitles.second(tags, kinds, -1, 'original');
      if (index < 0) {
        const want =
          subtitleLanguage() === 'interface' ? language() : subtitleLanguage();
        index = Math.max(0, Subtitles.pick(tags, kinds, want));
      }
      setSubtitle(index);
      feedback.show('closedCaptioning', tr('Subtitles on'), true);
    }
    rememberSubtitle(list, true, subtitle(), language());
  }
  function setSpeed(value: number) {
    speed.set(value);
    rememberChannel(props.channelKey, {rate: value});
    player?.command('speed', {value});
  }
  /** The panel over the player: More settings (`showPlayerControlsPanel`),
   * the subtitle list, danmaku, the subtitles, their style or the learning
   * drawer. */
  const beside = signal<
    '' | 'more' | 'list' | 'danmaku' | 'subtitles' | 'style' | 'learning'
  >('');
  const closePanel = () => (beside.set(''), showBars());
  const turnPanel = (which: 'more' | 'danmaku') =>
    beside.set(beside() === which ? '' : which);
  const listAsTab = () =>
    props.listInTab && !props.mini && playerLayout() !== 'fill';
  const listOpen = () =>
    listAsTab() ? subtitlesTabShown() : beside() === 'list';
  /** The subtitle list: in the page's Subtitles tab where it has one, else
   * over the picture. */
  function showList() {
    if (listAsTab()) {
      sideTab.set('subtitles');
    } else {
      beside.set('list');
    }
  }
  /** The bar's button opens the list and closes it. */
  function turnList() {
    if (!listOpen()) return showList();
    if (listAsTab()) subtitlesTabShown.set(false);
    else closePanel();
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
  const showPanel = (which: 'subtitles' | 'learning') => {
    beside.set(which);
    showBars();
  };
  const panel = signal<PanelState>({
    ...playerSession,
    mirrored: false,
    loopA: null,
    loopB: null,
    rotation: 0,
    zoom: 1,
    audioTracks: [],
    fileSubtitles: [],
    sleep: untracked(sleepLeft),
    subtitleText: '',
  });
  // The subtitle picked, the parts to skip, the loop and the turned or
  // zoomed picture are the video's own (the player resets what is mpv's).
  let panelVideo = untracked(videoKey);
  effect(() => {
    const now = videoKey();
    if (now === panelVideo) return;
    panelVideo = now;
    untracked(() => {
      subtitle.set(-1);
      secondShown.set(-1);
      lastSubtitle = -1;
      marked.set({of: '', parts: []});
      player?.command('skips', {segments: []});
      change({
        loopA: null,
        loopB: null,
        mirrored: false,
        rotation: 0,
        zoom: 1,
      });
      // iOS and macOS keep the mirror on the view until told.
      applyPicture();
    });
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
  // Nothing is told when nothing changed: every reader of the panel's
  // state runs again at each new one.
  const change = (part: Partial<PanelState>) => {
    const now = panel();
    const keys = Object.keys(part) as (keyof PanelState)[];
    if (!keys.some(key => now[key] !== part[key])) return;
    const next = {...now, ...part};
    const {pinned, audioOnly, stats, fit} = next;
    Object.assign(playerSession, {pinned, audioOnly, stats, fit});
    panel.set(next);
  };
  // The sleep timer outlasts this player; it pauses whichever shows.
  effect(() => {
    const sleep = sleepLeft();
    untracked(() => change({sleep}));
  });
  cleanup(sleepPauses(() => player?.command('pause', {on: true})));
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
      feedback.show(
        'repeatOnce',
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
    feedback.show('repeatOnce', tr('Looping {0} – {1}', clock(a), clock(b)));
  }
  /** Saves the frame without subtitles in Pictures/Lumtub and puts it on
   * the clipboard (`captureScreenshot`). */
  async function screenshot() {
    const failed = () => {
      feedback.show('warningCircle', tr('Screenshot failed'));
      say(tr('Screenshot failed'));
    };
    const path = Screenshots.path(
      props.title,
      position(),
      Date.now() - new Date().getTimezoneOffset() * 60_000,
    );
    if (!path) return failed();
    player?.command('screenshot', {path});
    for (let waited = 0; waited < SCREENSHOT_WAIT; waited += SCREENSHOT_POLL) {
      await new Promise(done => setTimeout(done, SCREENSHOT_POLL));
      const image = Screenshots.image(path);
      if (!image) continue;
      await Clipboard.writeImage(image).catch(() => undefined);
      feedback.show('camera', tr('Screenshot saved and copied'), true);
      return say(tr('Screenshot saved: {0}', path), {
        label: tr('Open folder'),
        run: () => Downloads.reveal(path),
      });
    }
    failed();
  }
  function copySubtitle() {
    const second = secondShown() >= 0 ? secondText() : '';
    const text = [panel().subtitleText, second]
      .map(t => t.trim())
      .filter(Boolean)
      .join('\n');
    if (!text) return;
    void Clipboard.writeText(text).then(() =>
      feedback.show('copy', tr('Subtitle copied')),
    );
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
  const panelActions = {
    togglePinned,
    toggleAudioOnly: toggleListenOnly,
    toggleMirror: () => (change({mirrored: !panel().mirrored}), applyPicture()),
    toggleStats,
    markLoop,
    enterMini: () => {
      closePanel();
      if (fullscreenNow()) fullScreen();
      back();
    },
    setFit: (fit: string) => (change({fit}), applyFit()),
    setRotation: (rotation: number) => (change({rotation}), applyPicture()),
    setZoom: (zoom: number) => (change({zoom}), applyPicture()),
    openPictureSettings: () => (
      closePanel(),
      navigate({name: 'settings', category: 'picture'})
    ),
    setAudioTrack: (id: number) => player?.command('audioTrack', {id}),
    setAudioLanguage: (code: string) => {
      closePanel();
      props.onAudio(code, position());
    },
    setSleep: setSleepTimer,
    setSpeed,
    setQuality: (height: number) => (
      warnOfQuality(height),
      props.onQuality(height, position())
    ),
    openSubtitles: () => showPanel('subtitles'),
    screenshot: () => (closePanel(), void screenshot()),
    openSubtitleList: () => (closePanel(), showList()),
    copySubtitle: () => (closePanel(), copySubtitle()),
    reload: () => (closePanel(), props.onQuality(props.maxHeight, position())),
    openShortcuts: () => shortcutHelpOpen.set(true),
    close: closePanel,
  };
  function fill() {
    // The video grows into the window, not cut to it.
    expanding(320, [0.645, 0.045, 0.355, 1]);
    playerLayout.set(playerLayout() === 'fill' ? framedLayout() : 'fill');
    if (playerLayout() !== 'fill') win.setMode('normal');
  }
  function fullScreen() {
    const on = !fullscreenNow();
    win.setMode(on ? 'fullScreen' : 'normal');
    playerLayout.set(on ? 'fill' : framedLayout());
  }
  /** The screen is locked against touches but the lock (`_locked`). */
  const locked = signal(false);
  /** The rotation is locked to the way the phone was held
   * (`_orientationLocked`). */
  const rotationLocked = signal(false);
  const fullscreenNow = () => isFullScreen(win.state()?.mode);
  function toggleLock() {
    locked.set(!locked());
    feedback.show(
      locked() ? 'lock' : 'lockOpen',
      locked() ? tr('Locked') : tr('Unlocked'),
    );
    showBars();
  }
  /** The way the screen is held (`SystemChrome.setPreferredOrientations`). */
  const held = signal<Held>('');
  function holdScreen(way: Held) {
    held.set(way);
    void Phone.lockOrientation(way);
  }
  function toggleRotation() {
    const landscape = windowSize().width > windowSize().height;
    const on = !rotationLocked();
    rotationLocked.set(on);
    showBars();
    holdScreen(on ? (landscape ? 'landscape' : 'portrait') : '');
    feedback.show(
      'deviceRotate',
      on
        ? landscape
          ? tr('Locked to landscape')
          : tr('Locked to portrait')
        : tr('Rotate with the phone'),
    );
  }
  // Full screen turns the screen to the video's shape, unless a turn of the
  // phone brought it there; turning a phone sideways enters full screen and
  // turning it back leaves (`didChangeMetrics`).
  let byRotation = false;
  let waitUpright = false;
  let turnedScreen = false;
  const sideways = () => windowSize().width > windowSize().height;
  effect(() => {
    if (!touchFirst || tv() || props.mini) return;
    const full = playerLayout() === 'fill';
    untracked(() => {
      if (!full) {
        if (byRotation || turnedScreen) waitUpright = sideways();
        byRotation = false;
        if (turnedScreen && !rotationLocked()) holdScreen('');
        turnedScreen = false;
      } else if (!byRotation && !rotationLocked()) {
        turnedScreen = true;
        holdScreen(aspect() < 1 ? 'portrait' : 'landscape');
      }
    });
  });
  effect(() => {
    if (props.mini || !isPhone()) return;
    const turned = sideways();
    untracked(() => {
      if (!turned) waitUpright = false;
      const full = playerLayout() === 'fill';
      const next = Phone.turned(turned, full, byRotation, waitUpright);
      if (next === 'enter') {
        byRotation = true;
        playerLayout.set('fill');
      } else if (next === 'leave') playerLayout.set(framedLayout());
    });
  });
  // The system's bars leave a video that fills the screen
  // (`SystemUiMode.immersiveSticky`).
  if (touchFirst && !tv()) {
    const bare = computed(() => !props.mini && playerLayout() === 'fill');
    effect(() => Phone.hideBars(bare()));
    cleanup(() => Phone.hideBars(false));
  }
  // Leaving the player lets the screen rotate again.
  cleanup(() => {
    if (rotationLocked() || turnedScreen) holdScreen('');
  });
  function cast() {
    askCast({
      id: props.id,
      title: props.title,
      // A video opened from a link or a notification is listed by neither.
      channel: props.channel || (props.creator ?? ''),
      thumbnail:
        props.thumbnail ||
        (props.id ? `https://i.ytimg.com/vi/${props.id}/mqdefault.jpg` : ''),
      live: props.live,
      position: position(),
      source: props.playable.source,
      subtitle: subtitle(),
      second: secondShown(),
      language:
        props.playable.subtitles[subtitle() < 0 ? secondShown() : subtitle()]
          ?.language ?? '',
      playing: playing(),
      pause: () => player?.command('pause', {on: true}),
      play: () => player?.command('pause', {on: false}),
      seek,
    });
  }
  /** The buttons for a line, [width] wide, [few] of them on a narrow bar. */
  const lineControls = (few: boolean, width: number) => (
    <If when={learningControls()}>
      <LineControls
        study={study}
        width={width}
        iconSize={20}
        few={few}
        looping={panel().loopB !== null}
        lines={lineButtons()}
        second={secondShown() >= 0}
        blur={blurSecondary()}
        revealed={revealed()}
        onStep={stepLine}
        onLoop={() => loopLine()}
        onReveal={() => revealed.set(!revealed())}
      />
    </If>
  );

  // Settings' "Pause when minimized / play when restored", else "Audio
  // only when minimized", also in the tray: no picture is decoded while it
  // cannot be seen.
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
  const minimized = signal(false);
  cleanup(win.on('modeChange', e => minimized.set(e.minimized)));
  const outOfSight = computed(() => minimized() || inTray());
  let wasOutOfSight = false;
  effect(() => {
    const now = outOfSight();
    if (now === wasOutOfSight) return;
    wasOutOfSight = now;
    untracked(() => hidden(now));
  });
  // Nobody sees a computer's window, also with the screen locked: Windows
  // draws the picture small then, and a long pause lets its cache go.
  const unseen = computed(
    () => !ANDROID && platform.os !== 'ios' && lifecycle() === 'background',
  );
  effect(() => {
    const on = unseen();
    player?.command('unseen', {on});
  });
  effect(() => {
    if (!ANDROID && platform.os !== 'ios') return;
    const away = lifecycle() === 'background';
    // iOS's picture in picture goes on playing behind the home screen.
    // Nor is a video paused that is about to go there on leaving.
    const toPip = platform.os === 'ios' && pipOnLeave() && !props.mini;
    untracked(() => hidden(away && !toPip && !systemPip()));
  });
  // Android and iOS: going home while the video plays on the watch page
  // enters picture in picture, when Settings chose it (Flutter's `autoPip`).
  effect(() => {
    if (!SYSTEM_PIP) return;
    const auto = pipOnLeave() && !tv() && !props.mini && playing();
    const ratio = Number.isFinite(aspect()) ? aspect() : 0;
    untracked(() => player?.command('pip', {auto, aspect: ratio}));
  });

  // Android: the screen switches to a refresh rate the video's frame rate
  // divides while it plays (Flutter's `_fitFrameRate`).
  effect(() => {
    if (!ANDROID) return;
    // Kept while paused: switching back and forth blanks a TV's screen.
    const want = matchFrameRate() ? fps() : 0;
    untracked(() => player?.command('frameRate', {fps: want}));
  });

  /** [action], unless Settings turned the keyboard controls off. */
  const key = (action: () => void) => () => {
    if (keyboardControls()) action();
  };
  /** The next speed of the list above or below the one now. */
  const stepSpeed = (up: boolean, times = 'x') => {
    const list = speeds();
    const next = up
      ? list.find(s => s > speed() + 1e-9)
      : [...list].reverse().find(s => s < speed() - 1e-9);
    if (next === undefined) return;
    setSpeed(next);
    feedback.show(up ? 'fastForward' : 'speedometer', `${next}${times}`, up);
  };
  const scaleSubtitles = (by: number) => {
    const scale = Math.round((subtitleLook().scale + by) * 10) / 10;
    if (scale < 0.5 || scale > 3) return;
    useSubtitleLook({scale});
    feedback.show('closedCaptioning', `${scale.toFixed(1)}×`, true);
  };
  // Learning: studying the video, the drawer beside it and the second subtitle.
  const study = createStudy({
    id: () => props.id,
    title: () => props.title,
    live: () =>
      Boolean(props.live) ||
      (!learningMode() && !pauseEachLine() && !skipSilence()),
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
    clearLoop: () => {
      change({loopA: null, loopB: null});
      player?.command('abLoop', {});
    },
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
  // Pause after each line: the player pauses at the ends of these lines,
  // by Settings, and in a study while reading with subtitles.
  const linePausing = () => {
    const view = study.view();
    return !view || view.done || view.rating
      ? pauseEachLine()
      : view.step === 1;
  };
  effect(() => {
    void props.playable.source;
    const lines = study.lines();
    untracked(() =>
      player?.command('linePause', {
        on: linePausing(),
        starts: lines.map(l => l.start),
        ends: lines.map(l => l.end),
      }),
    );
  });
  effect(() => {
    const on = linePausing();
    untracked(() => player?.command('linePause', {on}));
  });
  const secondText = signal('');
  /** "Read subtitles aloud": both lines at once, as they arrive apart and
   * the second saying would cut off the first. */
  let saying: ReturnType<typeof setTimeout> | undefined;
  const sayLines = () => {
    if (!speakSubtitles()) return;
    if (saying) clearTimeout(saying);
    saying = setTimeout(() => {
      const second = secondShown() >= 0 ? secondText() : '';
      const text = [panel().subtitleText, second].filter(Boolean).join('\n');
      if (text) announce(text);
    }, 50);
  };
  cleanup(() => saying && clearTimeout(saying));
  /** The languages of the subtitles showing. */
  const lineLanguages = computed(() => {
    const of = (track: number) =>
      props.playable.subtitles[track]?.language ?? '';
    return {language: of(subtitle()), secondLanguage: of(secondShown())};
  });
  // The word card, the subtitle list and the explanation of a line read the
  // lines and play them here.
  const lineReader: LinePlayer = {
    id: () => props.id,
    title: () => props.title,
    automatic: () =>
      ['automatic', 'speech'].includes(
        props.playable.subtitles[subtitle()]?.kind ?? '',
      ),
    position,
    volume,
    heard: () =>
      [subtitle(), secondShown()].flatMap(
        i => props.playable.subtitles[i]?.language ?? [],
      ),
    playing,
    pause: on => player?.command('pause', {on}),
    lines: study.lines,
    hidden: () => hiding(),
    hear: study.hear,
    taken: start => (study.takes(), Shadow.has(start)),
    compare: start => void study.compare(start),
  };
  linePlayer.set(lineReader);
  cleanup(
    () => untracked(linePlayer) === lineReader && linePlayer.set(undefined),
  );
  const revealed = signal(false);
  // A blurred translation shown with the key or the eye is blurred again at
  // the next line, in the mini player too.
  let shownFor = '';
  effect(() => {
    const line = secondText().trim();
    const on = revealed();
    untracked(() => {
      if (!on) shownFor = '';
      else if (line && line !== shownFor) {
        if (shownFor) revealed.set(false);
        else shownFor = line;
      }
    });
  });
  const hiding = () => study.view()?.hidden ?? false;
  const studying = () => learningMode() && !props.live && !props.mini && !pip();
  const studyBar = () => <StudyBar study={study} position={position()} />;
  const blurring = () =>
    blurSecondary() &&
    secondShown() >= 0 &&
    learningMode() &&
    !props.mini &&
    // iOS's picture in picture shows only what mpv draws.
    !systemPip() &&
    !pip();
  /** The buttons for learning a line show once the subtitles pause after each line. */
  const lineButtons = () =>
    pauseEachLine() && (subtitle() >= 0 || secondShown() >= 0);
  // The eye alone needs no pause after each line.
  const learningControls = () =>
    learningMode() && (lineButtons() || blurring());
  /** Loops [line], or the line now, or ends the loop already set (`lineLoop`). */
  function loopLine(line = study.lineAt(0)) {
    if (subtitle() < 0 && secondShown() < 0) return;
    const off = panel().loopB !== null;
    if (off) {
      // Playback goes on from where it is.
      change({loopA: null, loopB: null});
      player?.command('abLoop', {});
    } else if (!line) player?.command('lineLoop', {});
    else loop(line);
    if (!off) resumePlaying();
    feedback.show(
      'repeatOnce',
      off ? tr('Line loop off') : tr('Loop this line'),
    );
  }
  function loop(line: {start: number; end: number; seek: number}) {
    change({loopA: line.start, loopB: line.end});
    player?.command('abLoop', {a: line.start, b: line.end});
    seek(line.seek);
  }
  const resumePlaying = () => {
    if (!playing()) player?.command('pause', {on: false});
  };
  /** Line by line through the subtitles, as Language Reactor's A and D;
   * 0 replays the line shown. */
  function stepLine(skip: number) {
    if (subtitle() < 0 && secondShown() < 0) return;
    const line = study.lineAt(skip);
    // A loop going on moves to that line.
    if (line && panel().loopB !== null) loop(line);
    else if (line) seek(line.seek);
    else player?.command('subSeek', {skip});
    resumePlaying();
    feedback.show(
      skip < 0
        ? 'skipBackFill'
        : skip > 0
          ? 'skipForward'
          : 'arrowCounterClockwise',
      skip < 0
        ? tr('Previous line')
        : skip > 0
          ? tr('Next line')
          : tr('Replay this line'),
      true,
    );
  }
  function stepChapter(forward: boolean) {
    const target = chapterStep(props.chapters, position(), forward);
    if (!target) return;
    seek(target.start);
    feedback.show(
      forward ? 'skipForward' : 'skipBackFill',
      target.title || (forward ? tr('Next chapter') : tr('Previous chapter')),
      true,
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
  // The video waits under an explanation of one of its lines.
  effect(() => {
    if (explaining())
      untracked(() => playing() && player?.command('pause', {on: true}));
  });
  /** Pausing after each line on or off. */
  function toggleLinePause() {
    useSwitch(pauseEachLine, !pauseEachLine());
    feedback.show(
      pauseEachLine() ? 'pauseFill' : 'playFill',
      pauseEachLine()
        ? tr('Pause after each line on')
        : tr('Pause after each line off'),
    );
  }
  /** The seek forward key: a press steps, and the Right arrow held plays
   * faster until let go, as a held mouse button does. */
  function stepOrHurry(key?: {keystroke: string}) {
    const step = () => seekBy(seekSeconds());
    if (touchFirst || key?.keystroke !== 'right' || !playing() || props.mini)
      return step();
    void RightArrow.held().then(held => {
      if (!held) return step();
      hurry();
      void RightArrow.letGo().then(holdEnd);
    });
  }
  // Settings' keys for each action (Controls & shortcuts).
  const actions: Record<string, (key?: {keystroke: string}) => void> = {
    playPause: () => (toggle(), showBars()),
    seekBack: () => seekBy(-seekSeconds()),
    seekForward: stepOrHurry,
    longSeekBack: () => seekBy(-longSeekSeconds()),
    longSeekForward: () => seekBy(longSeekSeconds()),
    volumeUp: () => stepVolume(true),
    volumeDown: () => stepVolume(false),
    mute: () => (setMuted(!muted()), showVolume()),
    slower: () => stepSpeed(false),
    faster: () => stepSpeed(true),
    fullscreen: fullScreen,
    next: () => props.onNext(),
    previous: openPrevious,
    frameBack: () => stepFrame(true),
    frameForward: () => stepFrame(false),
    start: () => jumpTo(false),
    end: () => jumpTo(true),
    theater: () => setTheater(playerLayout() !== 'theater'),
    fillWindow: fill,
    lightsOff: () => !filling() && lightsOff.set(!lightsOff()),
    captions: toggleSubtitles,
    captionsBigger: () => scaleSubtitles(0.1),
    captionsSmaller: () => scaleSubtitles(-0.1),
    screenshot: () => void screenshot(),
    copySubtitle: copySubtitle,
    miniPlayer: () =>
      props.mini ? props.onExpand() : panelActions.enterMini(),
    lineBack: () => stepLine(-1),
    lineNext: () => stepLine(1),
    lineReplay: () => stepLine(0),
    lineLoop: () => loopLine(),
    shadow: () => void study.record(),
    linePause: toggleLinePause,
    revealTranslation: () => secondShown() >= 0 && revealed.set(!revealed()),
    saveNote: saveNote,
    stats: toggleStats,
    chapterBack: () => stepChapter(false),
    chapterNext: () => stepChapter(true),
    pip: togglePip,
    audioOnly: toggleListenOnly,
    danmaku: toggleDanmaku,
    cast,
  };
  RightArrow.follow();
  const binding = {when: 'notEditing', overFocused: 'pointer'} as const;
  bindShortcuts(actions, binding);
  // With the keyboard controls off the keys do nothing, while the menus
  // and the tray still act. The newest binding of a key wins.
  effect(() => {
    if (keyboardControls()) return;
    const resting = shortcutKeys()
      .filter(e => e.action in actions)
      .flatMap(e => e.keys.map(k => [k, () => undefined] as const));
    cleanup(keymap.bind(Object.fromEntries(resting), binding));
  });
  // 0 to 9 jump to that tenth of the video; no setting gives these keys
  // away (`jumpToTenth`).
  const tenths = Object.fromEntries(
    Array.from({length: 10}, (_, tenth) => [
      `${tenth}`,
      key(() => {
        if (length() <= 0) return;
        seek((length() * tenth) / 10);
        feedback.show('skipForward', `${tenth * 10}%`, true);
      }),
    ]),
  );
  cleanup(keymap.bind(tenths, {when: 'notEditing', overFocused: 'pointer'}));

  const pip = () => playerLayout() === 'pip' && !props.mini;
  /** The layout Android's picture in picture was entered from. */
  let beforePip = untracked(playerLayout);
  /** The thin progress line along the bottom while the bars are hidden. */
  const lineShown = () =>
    !shown() &&
    !props.mini &&
    !pip() &&
    length() > 0 &&
    (progressLine() === 'always' ||
      (progressLine() === 'fullscreen' && fullscreenNow()));
  // Nothing on screen shows the position while the bars are hidden, so it
  // comes once a second then, not four times.
  effect(() => {
    const quiet = !shown() && !props.mini && !pip() && !lineShown();
    untracked(() => player?.command('progressQuiet', {on: quiet}));
  });
  /** A phone's mini player: a bar across the bottom of the window. */
  const bar = () => props.mini && isPhone();
  const touchPlayer: TouchPlayer = {
    video: videoKey,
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
    step: seekSeconds,
    seekBy: seconds => player?.command('seekBy', {seconds}),
    setVolume: value => setVolume(Math.min(volumeMax(), value)),
    setBrightness: value => useAdjustment({index: 0, value}),
    holdSpeed: rate => player?.command('speed', {value: rate}),
    setFit: fit => panelActions.setFit(fit),
    fullScreen,
    leave: () => back(),
    did: feedback.show,
  };
  // The screen is only the video's while a finger can reach the video.
  effect(() => {
    if (props.mini || pip() || lifecycle() === 'background')
      Phone.restoreBrightness();
  });
  cleanup(() => Phone.restoreBrightness());
  /** The speed before the mouse was held on the picture; none while it is
   * not held. */
  let heldRate: number | undefined;
  /** This press became a hold: letting go is no click. */
  let heldNow = false;
  /** A mouse button held on the playing picture doubles the speed until
   * let go (`_holdStart`), as a held finger does. */
  function holdStart() {
    heldNow = true;
    hurry();
  }
  function hurry() {
    if (heldRate !== undefined || !playing() || props.mini) return;
    heldRate = speed();
    const rate = Phone.heldRate(heldRate);
    player?.command('speed', {value: rate});
    feedback.show('fastForward', tr('Playing at {0}x', `${rate}`), true);
  }
  function holdEnd() {
    if (heldRate === undefined) return;
    player?.command('speed', {value: heldRate});
    heldRate = undefined;
  }
  const filling = () => playerLayout() === 'fill' || pip();
  /** The shape the picture is shown in: a forced ratio, else the video's. */
  const shape = () =>
    panel().fit === '4:3' ? 4 / 3 : panel().fit === '16:9' ? 16 / 9 : aspect();
  /** The black bar at each side of the picture in full screen, where the
   * bars' buttons stay inside the picture (`_letterbox`). */
  const letterbox = () => {
    const ratio = shape();
    const {width, height} = box();
    const whole = ['contain', '4:3', '16:9'].includes(panel().fit);
    if (!fullscreenNow() || !whole || !(ratio > 0) || !height) return 0;
    return Math.max(0, (width - height * ratio) / 2);
  };
  /** The video fills a window that is not full screen: there is no title bar
   * to hold, so the picture moves the window (`_movesWindow`). */
  const fillsWindow = () =>
    !touchFirst &&
    !tv() &&
    !props.mini &&
    playerLayout() === 'fill' &&
    !fullscreenNow();
  const windowMove = PanResponder.create({
    onMoveShouldSetPanResponder: (_, g) =>
      fillsWindow() &&
      heldRate === undefined &&
      Math.hypot(g.dx, g.dy) > WINDOW_DRAG_SLOP,
    onPanResponderGrant: () => void VideoWindow.drag(),
  });
  // The log says how the player was laid out when something went wrong.
  effect(() =>
    Logs.write(
      'info',
      `Player layout: ${props.mini ? 'mini' : playerLayout()}`,
    ),
  );
  useVideoShape(win, fillsWindow, shape);
  usePipWindow(
    win,
    () => pip() && !SYSTEM_PIP,
    shape,
    () => panel().pinned,
  );
  /** Picture in picture (`setPip`): out of full screen first. Android's and
   * iOS's is the system's, which says when it starts (`onPip`). */
  function togglePip() {
    if (SYSTEM_PIP) {
      const ratio = Number.isFinite(shape()) ? shape() : 0;
      return player?.command('enterPip', {aspect: ratio});
    }
    if (pip()) return playerLayout.set(framedLayout());
    closePanel();
    playerLayout.set('pip');
  }
  // Settings' "Subtitles in picture in picture" and "… in the mini player".
  // A small window's buttons take the place of its subtitles, which leave it
  // no room, while they show.
  const subtitlesShown = () =>
    pip() || systemPip()
      ? pipSubtitles() && !(pip() && shown())
      : props.mini
        ? miniPlayerSubtitles() && !shown()
        : true;
  // Learning mode: with a dictionary, the words of the first subtitle line
  // can be pressed.
  const learningLine = () =>
    learningMode() &&
    learningState().anyDictionary &&
    !pip() &&
    !systemPip() &&
    !props.mini;
  /** The app draws both lines itself, not mpv: the two keep clear of each
   * other only when one of them lays both out (`libassDraws`). */
  const ownLines = () => learningLine() || blurring();
  /** Android decodes the picture straight into the screen's surface, which
   * mpv draws nothing over (`android_output.rs`). */
  const straight = signal(false);
  /** The video whose subtitles no font of mpv's draws (Android): the app
   * draws them (`libassCantDraw`). */
  const undrawn = signal(-1);
  const appDraws = () => straight() || undrawn() === props.playable.source;
  // The study hides the subtitles for its blind steps.
  effect(() => {
    const on = subtitlesShown() && !hiding();
    // Without libass the app draws both lines (`UiSubtitle`).
    // iOS's picture in picture shows only what mpv draws.
    const byMpv =
      on &&
      !ownLines() &&
      !appDraws() &&
      // The still of sound-only play would cover mpv's text.
      !soundOnly() &&
      (libassSubtitles() || systemPip());
    untracked(() =>
      player?.command('subtitlesShown', {on, main: byMpv, second: byMpv}),
    );
  });
  // A moment after the lines are read, how much of the video the learner
  // knows, for its card in every list (`_rememberDifficulty`): once for a
  // video's lines, whatever else of the learning state changes meanwhile.
  const counts = computed(
    () =>
      !props.live && !props.mini && learningMode() && learningState().unlocked,
  );
  effect(() => {
    const [video, first] = [props.id, subtitle()];
    if (!video || first < 0 || !counts()) return;
    const source = props.playable.source;
    let wanted = true;
    let tries = 0;
    let timer = setTimeout(async function count() {
      const lines = await SubtitleList.lines(
        source,
        first,
        -1,
        'first',
        false,
      ).catch(() => []);
      if (!wanted) return;
      // Not there yet: asked for again, a few times.
      if (lines.length === 0) {
        if (++tries < 12) timer = setTimeout(count, 5000);
        return;
      }
      const read = await VideoWords.read(
        video,
        lines.map(l => l.text),
      ).catch(() => null);
      if (wanted && read) difficultyRevision.set(difficultyRevision() + 1);
    }, READ_AFTER);
    cleanup(() => {
      wanted = false;
      clearTimeout(timer);
    });
  });
  /** The picture's height: 16:9 of the page's width, at most most of the
   * window, unless it fills the window. */
  const framed = () => !props.mini && framedNow();
  /** The skin's frame and what it puts under the picture: not in full
   * screen, picture in picture or the mini player. */
  const skinned = () => !filling() && !props.mini && !pip();
  const inset = () => (skinned() ? skinFrameInset() : 0);
  const pictureHeight = () =>
    filling() || props.mini
      ? box().height
      : pictureSize(box(), framed(), inset()).height;
  const pictureWidth = () => pictureSize(box(), framed(), inset()).width;
  const pictureStyle = () =>
    bar()
      ? MINI_BAR_PICTURE
      : filling() || props.mini
        ? {flex: 1}
        : framed()
          ? {
              width: pictureWidth(),
              height: pictureHeight(),
              alignSelf: 'center' as const,
              overflow: 'hidden' as const,
            }
          : // The bars slide out over the picture's edges, behind which
            // they are gone (`_bar` in a `ClipRect`).
            {height: pictureHeight(), overflow: 'hidden' as const};
  /** What the video gives up of its box to a panel over the player, beside
   * which it goes on showing (`VideoObstructionAvoider`). */
  const givenUp = signal(0);
  const giveUp = (points: number) => {
    if (untracked(givenUp) === points) return;
    expanding(MAKE_ROOM, EASE_OUT_CUBIC_POINTS);
    givenUp.set(points);
  };
  effect(() => {
    const covers = panelCovers();
    const window = windowSize().width;
    // Measured again as the picture's own size changes.
    if (!covers || props.mini || pip() || !pictureWidth() || !box().width)
      return giveUp(0);
    let wanted = true;
    cleanup(() => (wanted = false));
    void props.stage.place().then(rect => {
      if (wanted && rect) giveUp(roomBeside(rect, covers, window));
    });
  });
  /** The part of the picture's box beside such a panel. The video is laid
   * over the page by the system, which rounds only its own corners, not
   * those of the boxes round it, and only those of a view that clips. */
  const besidePanel = (): ViewStyle => {
    const round = !square() && (framed() || (props.mini && !bar()));
    return {
      // Not on a phone's bar, which a finger swipes by the picture too.
      overflow: round ? 'hidden' : 'visible',
      borderRadius: !round ? 0 : framed() ? token('radius-lg') : MINI_RADIUS,
      position: 'absolute',
      left: rtl() ? givenUp() : 0,
      top: 0,
      right: rtl() ? 0 : givenUp(),
      bottom: 0,
    };
  };
  /** The widest a subtitle line the app draws gets. */
  const widest = (): LineWidth =>
    `${SubtitleStyle.lineShare(pictureWidth() - givenUp(), pictureHeight(), aspect() || 0)}%`;
  // The subtitles' size follows the picture's box, once it has settled.
  effect(() => {
    const view = {
      width: bar() ? ((MINI_BAR - 2) * 16) / 9 : pictureWidth() - givenUp(),
      height: bar() ? MINI_BAR - 2 : pictureHeight(),
      aspect: Number.isFinite(aspect()) ? aspect() : 0,
      stretched: panel().fit === 'fill',
      small: pip() || props.mini,
      mini: props.mini && !systemPip(),
    };
    const timer = setTimeout(
      () => player?.command('subtitleView', view),
      VIEW_SETTLES,
    );
    cleanup(() => clearTimeout(timer));
  });
  // Blurred translation where the app does not draw the second line itself:
  // mpv blurs its own (`secondBlurred`).
  effect(() => {
    const on =
      blurSecondary() &&
      learningMode() &&
      !revealed() &&
      (Boolean(props.mini) || pip() || systemPip());
    untracked(() => player?.command('blurSecond', {on}));
  });
  // What mpv draws goes above the bottom bar while the bars show.
  effect(() => {
    const bars = {up: shown() && !props.mini && !pip(), touch: fingers()};
    untracked(() => player?.command('subtitleBars', bars));
  });
  // A fit that depends on the box's shape follows it.
  effect(() => {
    box();
    filling();
    if (untracked(panel).fit.startsWith('fit')) untracked(applyFit);
  });

  /** Speech recognition, offered while the video has no subtitles. */
  const offer = () => {
    const of = props.id;
    return props.playable.subtitles.length === 0 &&
      panel().fileSubtitles.length === 0 &&
      of
      ? {
          id: of,
          playable: props.playable,
          onDone: (index: number) => {
            // Another video may show by now.
            if (subtitlesOn() && props.id === of) setSubtitle(index);
          },
        }
      : undefined;
  };
  /** Whether a panel can lie over the player: not over the mini player or
   * picture in picture. */
  const roomy = () => !props.mini && !pip();
  const panels = (
    <>
      <Panel when={beside() === 'list' && roomy()}>
        {() => (
          <SubtitleListPanel
            of={{
              id: props.id,
              source: props.playable.source,
              first: subtitle(),
              second: secondShown(),
            }}
            position={position()}
            onSeek={s => seek(s)}
            onClose={closePanel}
            offer={offer()}
          />
        )}
      </Panel>
      <Panel when={beside() === 'subtitles' && roomy()}>
        {() => (
          <SubtitlePanel
            subtitles={props.playable.subtitles}
            source={props.playable.source}
            first={subtitle()}
            second={secondShown()}
            loading={loadingTracks()}
            onFirst={setFirst}
            onSecond={setSecond}
            fileTracks={panel().fileSubtitles}
            onFileTrack={id => {
              setSubtitle(-1);
              player?.command('fileSubtitle', {id});
            }}
            onList={() => (closePanel(), showList())}
            onStyle={() => beside.set('style')}
            onClose={closePanel}
            offer={offer()}
          />
        )}
      </Panel>
      <Panel when={beside() === 'style' && roomy()}>
        {() => (
          <SubtitleStylePanel
            onAll={() => (
              closePanel(),
              navigate({name: 'settings', category: 'subtitles'})
            )}
            onClose={closePanel}
          />
        )}
      </Panel>
      <Panel when={beside() === 'learning' && learningMode() && roomy()}>
        {() => (
          <LearningDrawer
            study={study}
            id={props.id}
            live={Boolean(props.live)}
            position={position()}
            playing={playing()}
            looping={panel().loopB !== null}
            loopA={panel().loopA}
            loopB={panel().loopB}
            onSeek={seek}
            onLoopLine={loopLine}
            onMarkLoop={markLoop}
            onClearLoop={() => (
              change({loopA: null, loopB: null}),
              player?.command('abLoop', {})
            )}
            onOpenList={() => (closePanel(), showList())}
            onClose={closePanel}
          />
        )}
      </Panel>
      <Panel when={beside() === 'danmaku' && roomy()}>
        {() => <DanmakuPanel onClose={closePanel} />}
      </Panel>
      <Panel when={beside() === 'more' && roomy()}>
        {() => (
          <MorePanel
            state={panel()}
            actions={panelActions}
            languages={props.playable.audioLanguages}
            speed={speed()}
            qualities={props.playable.qualities}
            maxHeight={props.maxHeight}
          />
        )}
      </Panel>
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
      <HeldScreen way={held()} />
      <If when={framed()}>
        <BackRow />
      </If>
      <SkinUnderPicture
        on={skinned()}
        fill={filling() || (Boolean(props.mini) && !bar())}
        width={framed() ? pictureWidth() : undefined}
        title={props.title}
        channel={props.channel}
        playing={playing()}
        position={position()}
        length={length()}
        volume={muted() ? 0 : volume()}
        onToggle={() => {
          toggle();
        }}
        onSeek={seek}
      >
        <View
          testID="picture"
          ref={(view: ViewRef) => props.stage.picture(view)}
          onLayout={props.stage.laid}
          class={framedCorners(framed())}
          style={{
            ...props.stage.style(),
            ...pictureStyle(),
            backgroundColor: tint('video'),
            cursor: shown() || props.mini ? 'auto' : 'none',
          }}
          onMouseMove={showBars}
          onMouseLeave={() =>
            (playing() || pip() || miniCard()) && shown.set(false)
          }
          onTouchStartCapture={e => touched.set(e.pointerType !== 'mouse')}
          onWheel={e => !props.mini && !pip() && !locked() && wheel(e)}
          onContextMenu={() =>
            !props.mini && !pip() && !locked() && rightClicked()
          }
          onMouseUp={e =>
            !props.mini && !pip() && !locked() && middleClicked(e)
          }
        >
          <Player
            ref={node => {
              player = node;
              const on = untracked(subtitlesShown) && !untracked(hiding);
              const byMpv =
                on && !untracked(ownLines) && untracked(libassSubtitles);
              if (!byMpv)
                node.command('subtitlesShown', {
                  on,
                  main: false,
                  second: false,
                });
              if (untracked(unseen)) node.command('unseen', {on: true});
            }}
            onAspect={e => {
              aspect.set(e.aspect);
              shownAspect.set(Number.isFinite(e.aspect) ? e.aspect : 0);
              fps.set(e.fps);
            }}
            onDirect={e => straight.set(e.on)}
            onCantDraw={() => undrawn.set(props.playable.source)}
            onSquare={e => square.set(e.on)}
            onPip={e => {
              // Android shrinks the whole page into the window; iOS takes
              // only the picture.
              if (!ANDROID) {
                systemPip.set(e.on);
                // Closed while the app is away: only the sound is left.
                if (!e.on && lifecycle() === 'background') hidden(true);
                return;
              }
              if (e.on) {
                if (playerLayout() !== 'pip') beforePip = playerLayout();
                playerLayout.set('pip');
              } else if (playerLayout() === 'pip') {
                playerLayout.set(beforePip);
                if (beforePip === 'fill') win.setMode('fullScreen');
              }
            }}
            onButton={e => {
              if (e.button === 'next') props.onNext();
              else if (e.button === 'previous') openPrevious();
              else if (e.button === 'raise') raise(win);
              else if (e.button === 'quit') void quit();
            }}
            hasPrevious={hasPrevious()}
            hasNext={props.hasNext}
            source={props.leaving ? 0 : props.playable.source}
            title={props.title}
            channel={props.channel}
            thumbnail={props.thumbnail}
            accessibilityLabel={props.title}
            onState={e => {
              if (e.state === 'ended' && state() !== 'ended') {
                if (exitFullscreenOnEnd() && !props.goesOn && fullscreenNow())
                  fullScreen();
                // "After this video": it is finished as always, and
                // nothing follows it.
                const sleeps = panel().sleep === SLEEP_AFTER;
                if (sleeps) {
                  setSleepTimer(SLEEP_OFF);
                  say(tr('Sleep timer: current video finished'));
                }
                props.onEnded(length(), sleeps);
                // "List loop" with nothing else in the list.
                if (!sleeps && replaysAfterEnd(playOrder())) {
                  seek(0);
                  player?.command('pause', {on: false});
                }
              }
              state.set(e.state);
              if (
                e.state === 'playing' ||
                e.state === 'paused' ||
                e.state === 'ended'
              )
                pictureFor.set(props.playable.source);
              const anew =
                e.state === 'playing' && startedFor() !== props.playable.source;
              if (anew) {
                startedFor.set(props.playable.source);
                openedAt = Date.now();
                PictureHealth.reset();
                clearTimeout(firstStats);
                firstStats = setTimeout(
                  () => player?.command('stats', {}),
                  500,
                );
              }
              if (e.state === 'playing' && started !== videoKey()) {
                const another = started !== '';
                started = videoKey();
                if (another) {
                  chosen = channelChoice(props.channelKey);
                  volume.set(
                    chosen?.volume ?? sessionVolume() ?? defaultVolume(),
                  );
                  speed.set(chosen?.rate ?? defaultSpeed());
                }
                // Settings' Autoplay off, or kept off mobile data: the
                // video opens paused on its first picture.
                const atOnce = Prefetch.autoplays(
                  autoPlay(),
                  autoPlayUnmeteredOnly(),
                );
                if (!atOnce) player?.command('toggle');
                if (!tv() && autoFullscreen() && !fullscreenNow()) fullScreen();
                if (another || speed() !== 1)
                  player?.command('speed', {value: speed()});
                // Said once, so a speed that came back on its own is not a
                // surprise (`_applyChannelPlayback`).
                if (
                  chosen?.rate !== undefined &&
                  chosen.rate !== defaultSpeed()
                )
                  say(
                    tr(
                      'This channel plays at its last speed, {0}x',
                      `${chosen.rate}`,
                    ),
                  );
                if (volumeBalance() > 0) balance();
                if (another || volume() !== 100)
                  player?.command('volume', {value: volume()});
                // The player outlives videos, so "off" is said too.
                if (another || playOrder() === 'singleCycle')
                  player?.command('loop', {
                    on: playOrder() === 'singleCycle',
                  });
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
                    secondLanguage() === 'interface'
                      ? language()
                      : secondLanguage(),
                    subtitleOriginal(),
                    props.playable.language,
                  );
                  // Out of sight a pause would let the system stop the app.
                  const waits =
                    atOnce && !props.live && lifecycle() !== 'background';
                  if (index >= 0) setSubtitle(index, waits);
                }
              }
              // The player drops both with every source, also when the same
              // video is opened again (another quality, a lost connection).
              if (anew) {
                if (sponsorBlock()) loadSkips();
                // Never for a livestream.
                if (skipSilence() && !props.live)
                  player?.command('silence', {on: true});
              }
              if (
                e.state === 'playing' &&
                subtitle() >= 0 &&
                subtitleShownFor !== props.playable.source
              ) {
                setSubtitle(trackAgain());
              }
              if (e.state === 'playing' && props.resume > 0) {
                seek(props.resume);
                props.onResumed(() => seek(0));
              }
              if (e.state === 'error')
                Logs.write(
                  'error',
                  `Playback failed ${props.id}: ${e.message}`,
                );
              failure.set(e.message ?? '');
              if (miniCard()) return;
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
            onReconnect={e => {
              if (e.at)
                say(tr('Connection lost, reconnecting from {0}…', e.at));
              props.onReconnect();
            }}
            onNotice={e => say(trMessage(e.text))}
            onFonts={() => void loadFontPacks('')}
            onSubtitleCame={e =>
              loadingTracks.set({
                ...loadingTracks(),
                [e.second ? 'second' : 'first']: -1,
              })
            }
            onSubtitleGrew={() => subtitlesGrown.set(subtitlesGrown() + 1)}
            onTracks={e =>
              change({audioTracks: e.audio, fileSubtitles: e.subtitles ?? []})
            }
            onSubText={e => {
              change({subtitleText: e.text});
              // Settings' "Read subtitles aloud".
              if (e.text) sayLines();
            }}
            onSecondText={e => {
              secondText.set(e.text);
              if (e.text) sayLines();
            }}
            onLineSound={study.cut}
            onHeld={e => waitsForSubtitles.set(e.on)}
            onStats={e => (
              figures.set(e),
              decoding.set(e),
              stepDownIfDropping(e)
            )}
            onLoop={e => {
              if (e.a !== null && e.b !== null)
                change({loopA: e.a, loopB: e.b});
              else if (untracked(panel).loopB !== null)
                change({loopA: null, loopB: null});
            }}
            onProgress={e => {
              Playback.seen();
              position.set(e.position);
              playingAt.set(e.position);
              playingLength.set(e.duration);
              buffered.set(e.buffered);
              if (e.duration > 0) length.set(e.duration);
              if (e.duration > 0)
                props.onProgress(
                  e.position,
                  e.duration,
                  state() === 'playing',
                  e.buffered,
                );
              time.set(e.time);
              total.set(e.length);
              study.tick(e.position);
            }}
            style={besidePanel()}
          />
          <If when={(!pictureUp() || soundOnly()) && state() !== 'error'}>
            <OpeningStill thumbnail={props.thumbnail} still={pictureUp()} />
          </If>
          <If when={!pip() && !(fingered() && !props.mini)}>
            <View
              accessible={false}
              style={{
                position: 'absolute',
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
              }}
              testID="picture-press"
              {...windowMove.panHandlers}
              onPressDown={() => (heldNow = false)}
              onLongPress={holdStart}
              onPressUp={holdEnd}
              onPress={e => {
                if (heldNow) return;
                if (bar()) return props.onExpand();
                // The first click of a double click has toggled already:
                // the second puts it back, so no click waits for another.
                toggle();
                showBars();
                if (e.clickCount !== 2 || tv()) return;
                if (props.mini) props.onExpand();
                else fullScreen();
              }}
            />
          </If>
          <If when={fingered() && !props.mini && !pip() && !locked()}>
            <TouchSurface player={touchPlayer} />
          </If>
          <If when={locked() && !props.mini && !pip()}>
            <View
              accessible={false}
              style={{
                position: 'absolute',
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
              }}
              onPress={showBars}
            />
          </If>
          <View
            accessible={false}
            style={{...besidePanel(), pointerEvents: 'box-none'}}
          >
            <If
              when={
                (!libassSubtitles() || appDraws() || soundOnly()) &&
                !bar() &&
                subtitlesShown() &&
                !hiding() &&
                !ownLines()
              }
            >
              <UiSubtitle
                text={panel().subtitleText}
                second={secondText()}
                {...lineLanguages()}
                height={pictureHeight()}
                widest={widest()}
                small={pip() || (props.mini ?? false)}
                bars={shown()}
              />
            </If>
            <If when={ownLines()}>
              <LearningLine
                onSwipe={stepLine}
                text={hiding() ? '' : panel().subtitleText}
                second={hiding() ? '' : secondText()}
                {...lineLanguages()}
                blur={blurring()}
                words={learningLine()}
                revealed={revealed()}
                onRevealed={on => revealed.set(on)}
                height={pictureHeight()}
                widest={widest()}
                bars={shown()}
                playing={playing()}
                onToggle={toggle}
              />
            </If>
          </View>
          <If
            when={
              pictureUp() && state() === 'buffering' && !waitsForSubtitles()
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
              <Delayed>
                <Spinner size={36} onPrimary />
              </Delayed>
            </View>
          </If>
          <If when={waitsForSubtitles()}>
            <View
              role="status"
              style={{
                position: 'absolute',
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
                alignItems: 'center',
                justifyContent: 'center',
                gap: space.md,
                pointerEvents: 'none',
              }}
            >
              <Spinner size={36} onPrimary />
              <Text
                style={{
                  color: tint('on-video'),
                  fontSize: type.body,
                  textShadow: [{x: 0, y: 0, blur: 4, color: tint('video')}],
                  ...shadowRoom(4),
                }}
              >
                {tr('Translating subtitles…')}
              </Text>
            </View>
          </If>
          <If when={!pip() && !props.mini}>{feedback.bubble()}</If>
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
                gap: space.sm,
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
                {tr('Playback failed: {0}', playbackText(failure()))}
              </Text>
              <Button
                label={tr('Retry')}
                icon="arrowClockwise"
                variant="soft"
                size="sm"
                onPress={retry}
              />
            </View>
          </If>
          <If when={lineShown()}>
            <View
              testID="thin-line"
              accessible={false}
              style={{
                position: 'absolute',
                left: 0,
                right: 0,
                bottom: 0,
                height: 2.5,
                backgroundColor: tint('on-video', 0.25),
                pointerEvents: 'none',
              }}
            >
              <View
                style={{
                  position: 'absolute',
                  left: 0,
                  top: 0,
                  bottom: 0,
                  width: `${Math.min(1, buffered() / length()) * 100}%`,
                  backgroundColor: tint('progress', 0.4),
                }}
              />
              <View
                class="bg-progress"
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
              position={drawn().position}
              buffered={drawn().buffered}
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
                  title={props.title}
                  onExpand={props.onExpand}
                  onClose={props.onClose}
                  player={{
                    playing: playing(),
                    position: drawn().position,
                    buffered: drawn().buffered,
                    length: length(),
                    onToggle: () => (toggle(), showBars()),
                    onSeek: s => (seek(s), showBars()),
                  }}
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
                  position={drawn().position}
                  buffered={drawn().buffered}
                  length={length()}
                  time={`${drawn().time} / ${drawn().total}`}
                  marks={props.chapters.map(c => c.start)}
                  segments={seekSegments(
                    marked().of === props.id ? marked().parts : [],
                    panel().loopA,
                    panel().loopB,
                  )}
                  heat={showHeatmap() ? (props.playable.heatmap ?? '') : ''}
                  preview={storyboardPreview(props.playable)}
                  labelOf={
                    props.chapters.length > 0
                      ? t =>
                          `${clock(t)} · ${props.chapters[chapterAt(props.chapters, t)]?.title ?? ''}`
                      : undefined
                  }
                  behind={liveBehind()}
                  onGoLive={goLive}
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
                    current: markedQuality(
                      props.maxHeight,
                      props.playable.qualities,
                    ),
                    onPick: h => (
                      warnOfQuality(h),
                      props.onQuality(h, position())
                    ),
                  })}
                  onSubtitles={() => showPanel('subtitles')}
                  onToggle={toggle}
                  onNext={props.onNext}
                  onSeek={s => (seek(s), showBars())}
                  onDanmaku={toggleDanmaku}
                  onMore={() => turnPanel('more')}
                  onShow={showBars}
                  focusPlay={focus => (focusPlay = focus)}
                />
              }
            >
              <PlayerBars
                ready
                shown={shown()}
                id={props.id}
                title={props.title}
                channel={props.channel}
                live={props.live}
                video={props.video}
                likes={props.likes}
                boxWidth={box().width}
                letterbox={letterbox()}
                playable={props.playable}
                playing={playing()}
                position={drawn().position}
                buffered={drawn().buffered}
                length={length()}
                time={drawn().time}
                total={drawn().total}
                chapters={props.chapters}
                segments={seekSegments(
                  marked().of === props.id ? marked().parts : [],
                  panel().loopA,
                  panel().loopB,
                )}
                hasNext={props.hasNext}
                muted={muted()}
                volume={volume()}
                speed={speed()}
                maxHeight={props.maxHeight}
                behind={liveBehind()}
                subtitle={subtitle()}
                second={secondShown()}
                captionsOpen={['subtitles', 'style'].includes(beside())}
                listOpen={listOpen()}
                danmakuOpen={beside() === 'danmaku'}
                moreOpen={beside() === 'more'}
                pinned={panel().pinned}
                audioOnly={panel().audioOnly}
                sleeping={panel().sleep !== SLEEP_OFF}
                lineControls={lineControls}
                onShow={showBars}
                onHover={over => overBar.set(over)}
                onFocus={inside => (barFocused.set(inside), showBars())}
                onToggle={toggle}
                onNext={() => props.onNext()}
                onSeek={seek}
                onMute={() => setMuted(!muted())}
                onVolume={setVolume}
                onVolumeOpen={open => (volumeOpen.set(open), showBars())}
                onSpeed={setSpeed}
                onQuality={h => (
                  warnOfQuality(h),
                  props.onQuality(h, position())
                )}
                onGoLive={goLive}
                onCaptions={() =>
                  ['subtitles', 'style'].includes(beside())
                    ? closePanel()
                    : showPanel('subtitles')
                }
                onList={turnList}
                onDanmakuPanel={() => turnPanel('danmaku')}
                onMore={() => turnPanel('more')}
                onCast={cast}
                onPip={togglePip}
                onFill={fill}
                onFullScreen={fullScreen}
              />
            </If>
          </If>
          <If
            when={
              !props.mini &&
              !pip() &&
              (locked() || tv() || fullscreenNow() || (touched() && !isPhone()))
            }
          >
            <LockColumn
              shown={shown()}
              locked={locked()}
              letterbox={letterbox()}
              rotation={
                isPhone() && !locked()
                  ? {
                      locked: rotationLocked(),
                      onPress: () => toggleRotation(),
                    }
                  : undefined
              }
              focus={focus => (focusLock = focus)}
              onLock={() => {
                // A TV's remote waits on it while the bars are hidden: OK
                // then plays or pauses, as without the lock.
                if (tv() && !shown()) return (toggle(), showBars());
                toggleLock();
              }}
            />
          </If>
          {/* A TV's player has no page under it. */}
          <If when={tv() && studying() && study.view()}>
            <View
              style={{
                position: 'absolute',
                left: 0,
                right: 0,
                alignItems: 'center',
                pointerEvents: 'box-none',
              }}
            >
              <View style={{width: STUDY_WIDTH, maxWidth: '100%'}}>
                {studyBar()}
              </View>
            </View>
          </If>
          <If
            when={
              learningMode() &&
              !props.mini &&
              !pip() &&
              beside() !== 'learning' &&
              !locked()
            }
          >
            <LearningEdge
              shown={shown()}
              onPress={() => showPanel('learning')}
            />
          </If>
          <If when={panel().stats && !props.mini && !pip()}>
            <PlayerStats figures={figures()} top={filling() ? 64 : 52} />
          </If>
          {panels}
        </View>
      </SkinUnderPicture>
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
      <If when={!filling() && !props.mini}>
        <View style={{flex: 1}}>
          <View
            style={{paddingHorizontal: watchesLikePhone() ? 0 : PICTURE_MARGIN}}
          >
            <CastBar seek={seek} />
          </View>
          <If when={studying()}>
            <View style={{paddingHorizontal: PICTURE_MARGIN}}>
              {studyBar()}
            </View>
          </If>
          {props.below}
          <Dark />
        </View>
      </If>
    </View>
  );
}

/** The mini player's buttons over its picture (lib/ui/mini_player.dart):
 * back to the watch page, play or pause, and close. */
/** The mini player's buttons over its picture (lib/ui/mini_player.dart):
 * back to the watch page, play or pause, and close. */
function MiniControls(props: {
  shown: boolean;
  title: string;
  onExpand: () => void;
  onClose: () => void;
  /** None while there is no video to play yet, or it failed. */
  player?: {
    playing: boolean;
    position: number;
    buffered: number;
    length: number;
    onToggle: () => void;
    onSeek: (seconds: number) => void;
  };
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
        // A click between the buttons reaches the picture under them.
        pointerEvents: props.shown ? 'box-none' : 'none',
      }}
    >
      <View
        style={{
          flexDirection: 'row',
          alignItems: 'center',
          padding: space.xs,
          paddingLeft: space.sm,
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
          variant="disc"
          width={32}
          height={32}
          iconSize={18}
          onPress={props.onExpand}
        />
        <Button
          label={tr('Close the mini player and stop playback')}
          icon="x"
          iconOnly
          variant="disc"
          width={32}
          height={32}
          iconSize={18}
          onPress={props.onClose}
        />
      </View>
      <If when={props.player}>
        {player => (
          <>
            <View
              style={{
                flex: 1,
                alignItems: 'center',
                justifyContent: 'center',
                pointerEvents: 'box-none',
              }}
            >
              <Button
                label={
                  player().playing ? tr('Pause (Space)') : tr('Play (Space)')
                }
                icon={player().playing ? 'pauseFill' : 'playFill'}
                iconOnly
                variant="disc"
                width={52}
                height={52}
                iconSize={26}
                onPress={player().onToggle}
              />
            </View>
            <View
              style={{
                paddingHorizontal: space.md,
                backgroundColor: tint('video', 0.7),
              }}
            >
              <VideoSeekBar
                label={tr('Playback progress')}
                position={player().position}
                buffered={player().buffered}
                length={player().length}
                onSeek={player().onSeek}
              />
            </View>
          </>
        )}
      </If>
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
          backgroundColor: tint('inverse-primary'),
        }}
      />
    </View>
  );
}

/** A phone's mini player (lib/ui/mini_player.dart `_bar`): beside the
 * picture the title and channel, which open the watch page again, then
 * play or pause and close; how far it played as a line along the top. */
function MiniBar(props: {
  playing?: boolean;
  title: string;
  channel: string;
  /** How far it played, 0 to 1. */
  progress?: number;
  /** None while there is no video to play yet, or it failed. */
  onToggle?: () => void;
  onExpand: () => void;
  onClose: () => void;
}) {
  return (
    <>
      <View
        accessible={false}
        style={{
          position: 'absolute',
          left: 0,
          right: 0,
          top: 0,
          height: 2,
          backgroundColor: tint('on-video', 0.24),
        }}
      />
      <View
        accessible={false}
        style={{
          backgroundColor: tint('inverse-primary'),
          position: 'absolute',
          left: 0,
          top: 0,
          height: 2,
          width: `${Math.min(1, Math.max(0, props.progress ?? 0)) * 100}%`,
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
      <If when={props.onToggle}>
        <Button
          label={props.playing ? tr('Pause (Space)') : tr('Play (Space)')}
          icon={props.playing ? 'pauseFill' : 'playFill'}
          iconOnly
          variant="ghost"
          width={48}
          iconSize={28}
          onPress={() => props.onToggle?.()}
        />
      </If>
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
