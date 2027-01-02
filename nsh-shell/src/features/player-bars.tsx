// The bars over the player's picture, on desktops, phones and tablets
// (lib/ui/player_controls.dart, player_controls_bottom.dart). They are the
// same while the video is fetched as while it plays: until [ready], what
// needs the video is drawn the same but does not act.

import {cleanup, type JSX, signal, Text, View} from 'nsh';
import {currentWindow} from 'nsh/desktop';
import {type Chapter, type Playable, type VideoSummary} from 'lumtub-native';
import {account, ratedCount, ratingOf} from '../app/account';
import {castSession} from '../app/cast';
import {clock} from '../app/clock';
import {isPhone, touchFirst} from '../app/form';
import {tv, TV} from '../app/tv';
import {tr} from '../app/l10n';
import {lightsOff} from '../app/lights';
import {droppedCap} from '../app/picture-health';
import {EASE_OUT_CUBIC_POINTS} from '../app/motion';
import {
  back,
  isFullScreen,
  navigate,
  playerLayout,
  setTheater,
} from '../app/nav';
import {contains, FAVORITES, toggle as toggleList} from '../app/playlists';
import {
  danmaku,
  showComments,
  showHeatmap,
  speeds,
  useDanmaku,
  volumeMax,
} from '../app/preferences';
import {shareLink} from '../app/share';
import {
  Button,
  expanding,
  fingers,
  Icon,
  type IconName,
  moving,
  PlayMark,
  Pressable,
  pressTarget,
  slopFor,
  space,
  tint,
  type,
  type SeekSegment,
  VideoSeekBar,
  VideoSelect,
  VideoSlider,
} from '../ui';
import {chapterAt, ChapterMenu} from './chapters';
import {storyboardPreview} from './storyboard';
import {sideTab, THEATER_BESIDE, theaterPanelOpen} from './watch-details';
import {likeFromPlayer} from './youtube-actions';

/** The bars' way in and out: `Ease.out`, as the Flutter app's slide them. */
export const BAR_EASE = 'cubic-bezier(0.215, 0.61, 0.355, 1)';

/** SponsorBlock's colour for each kind of part (`_sponsorColors`). */
const SPONSOR_COLORS: Record<string, string> = {
  sponsor: '#00d400',
  selfpromo: '#ffff00',
  interaction: '#cc00ff',
  intro: '#00ffff',
  outro: '#0202ed',
  preview: '#008fd6',
  music_offtopic: '#ff9900',
  filler: '#7300ff',
};

/** What the seek bar draws in its own colours: the parts SponsorBlock
 * marked, then the A–B loop, one second long until B is set. */
export function seekSegments(
  marked: {start: number; end: number; category: string}[],
  loopA: number | null,
  loopB: number | null,
): SeekSegment[] {
  const parts = marked.map(part => ({
    start: part.start,
    end: part.end,
    color: SPONSOR_COLORS[part.category] ?? SPONSOR_COLORS.sponsor,
  }));
  if (loopA !== null)
    parts.push({
      start: loopA,
      end: loopB ?? loopA + 1,
      color: tint('on-video', 0.8),
    });
  return parts;
}

/** The controls' gradient, transparent to 75 % black. */
export const SHADE = () => tint('video', 0.75);

export function PlayerBars(props: {
  /** The video is open: every control acts. */
  ready: boolean;
  shown: boolean;
  /** Only the way out: the video could not be opened. */
  failed?: boolean;
  /** The id of the video, empty for a local file. */
  id: string;
  title: string;
  /** Under the title in full screen. */
  channel: string;
  live: boolean;
  /** For the buttons of a phone's fullscreen; none for a local file. */
  video?: VideoSummary;
  likes?: number | null;
  boxWidth: number;
  /** The black bar at each side of the picture, in full screen. */
  letterbox?: number;
  /** What was resolved; none while it is fetched. */
  playable?: Playable;
  playing: boolean;
  position: number;
  buffered: number;
  length: number;
  time: string;
  total: string;
  chapters: Chapter[];
  /** What the seek bar draws in its own colours. */
  segments?: SeekSegment[];
  hasNext: boolean;
  muted: boolean;
  volume: number;
  speed: number;
  maxHeight: number;
  /** A live stream is behind its newest moment. */
  behind: boolean;
  /** A subtitle is shown, and the second one, -1 or lower for none. */
  subtitle: number;
  second: number;
  captionsOpen: boolean;
  listOpen: boolean;
  danmakuOpen: boolean;
  moreOpen: boolean;
  pinned: boolean;
  audioOnly: boolean;
  sleeping: boolean;
  /** The buttons for learning a line, as wide as the bar's. */
  lineControls?: (few: boolean, width: number) => JSX.Element;
  onShow: () => void;
  onHover: (over: boolean) => void;
  /** The keyboard's focus is in a bar. */
  onFocus: (inside: boolean) => void;
  onToggle: () => void;
  onNext: () => void;
  onSeek: (seconds: number) => void;
  onMute: () => void;
  onVolume: (value: number) => void;
  /** The volume slider opened or closed: the bars stay while it is open. */
  onVolumeOpen: (open: boolean) => void;
  onSpeed: (value: number) => void;
  onQuality: (height: number) => void;
  onGoLive: () => void;
  onCaptions: () => void;
  onList: () => void;
  onDanmakuPanel: () => void;
  onMore: () => void;
  onCast: () => void;
  onPip: () => void;
  onFill: () => void;
  onFullScreen: () => void;
}) {
  const win = currentWindow();
  const fullscreenNow = () => isFullScreen(win.state()?.mode);
  const filling = () => ['fill', 'pip'].includes(playerLayout());
  /** A phone not in full screen has the compact bar: the seek bar between
   * play and the time (`_bottomBar`); a narrow one has fewer buttons. */
  const compact = () => isPhone() && !fullscreenNow();
  const narrow = () =>
    compact() || (isPhone() && fullscreenNow() && props.boxWidth < 600);
  /** The bottom bar's buttons (`_IconBtn`): 44 under a finger. */
  const bw = () => (isPhone() || fingers() ? 44 : filling() ? 42 : 35);
  const bh = () => (fingers() ? 44 : 34);
  /** The top bar's are narrower under a pointer. */
  const tw = () => (fingers() ? 44 : 34);
  /** The pointer is over a bar: a focus it brings is not the keyboard's. */
  let pointed = false;
  const seekBar = () => (
    <VideoSeekBar
      label={tr('Playback progress')}
      position={props.position}
      buffered={props.buffered}
      length={props.length}
      marks={props.chapters.map(c => c.start)}
      segments={props.segments}
      heat={showHeatmap() ? (props.playable?.heatmap ?? '') : ''}
      preview={props.playable ? storyboardPreview(props.playable) : undefined}
      labelOf={
        props.chapters.length > 0
          ? t =>
              `${clock(t)} · ${props.chapters[chapterAt(props.chapters, t)]?.title ?? ''}`
          : undefined
      }
      onSeek={s => (props.onSeek(s), props.onShow())}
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
      label={props.playing ? tr('Pause (Space)') : tr('Play (Space)')}
      icon={props.playing ? 'pauseFill' : 'playFill'}
      iconOnly
      variant="video"
      width={fingers() ? 48 : 42}
      height={fingers() ? 40 : 34}
      // Phosphor's triangle fills more of its box than Flutter's icon.
      iconSize={fingers() ? 20 : 16}
      glyph={size => (
        <PlayMark
          playing={props.playing}
          size={size}
          color={tint('on-video')}
        />
      )}
      waiting={!props.ready}
      onPress={() => (props.onToggle(), props.onShow())}
    />
  );
  const timeText = () => (
    <Text
      style={{
        color: tint('on-video'),
        fontSize: type.caption,
        fontVariant: ['tabular-nums'],
      }}
    >
      {`${props.time} / ${props.total}`}
    </Text>
  );
  // A video without subtitles keeps the button: speech recognition and a
  // file of one's own are behind it.
  const subtitleButtons = () => (
    <If when={!props.live || (props.playable?.subtitles.length ?? 0) > 0}>
      <Button
        label={tr('Subtitles')}
        icon={props.subtitle >= 0 ? 'closedCaptioning' : 'subtitlesSlash'}
        iconOnly
        fill={props.subtitle >= 0}
        variant="video"
        active={props.captionsOpen || props.second >= 0}
        width={bw()}
        height={bh()}
        iconSize={22}
        waiting={!props.ready}
        onPress={props.onCaptions}
      />
      <If when={props.subtitle >= 0 || props.second >= 0}>
        <Button
          label={tr('Subtitle list')}
          icon="textAlignLeft"
          iconOnly
          variant="video"
          active={props.listOpen}
          width={bw()}
          height={bh()}
          iconSize={20}
          onPress={() => (props.onShow(), props.onList())}
        />
      </If>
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
      height={bh()}
      iconSize={24}
      onPress={props.onFullScreen}
    />
  );
  /** The like, comments, favorites and share buttons, in the top bar of a
   * phone's fullscreen (`_countButtons`). */
  const sideButtons = () =>
    isPhone() && fullscreenNow() && props.video && props.boxWidth >= 600;
  return (
    <>
      <View
        class={moving('transition-transform duration-200')}
        style={{
          position: 'absolute',
          left: 0,
          right: 0,
          top: 0,
          // Out over the edge by its own height, as `_bar` slides.
          translate: props.shown ? '0 0' : '0 -100%',
          transitionTimingFunction: BAR_EASE,
          backgroundImage: `linear-gradient(to top, transparent, ${SHADE()})`,
          paddingLeft: fullscreenNow() ? space.sm : space.xs,
          paddingRight: space.sm,
          paddingTop: fullscreenNow() ? space.sm : space.xs,
          paddingBottom: space.lg,
          pointerEvents: 'box-none',
        }}
        onMouseEnter={() => ((pointed = true), props.onHover(true))}
        onMouseLeave={() => (
          (pointed = false),
          props.onHover(false),
          props.onShow()
        )}
        // A click presses without focusing: this is the keyboard's focus,
        // but for a slider a pointer has hold of.
        onFocusIn={() => !pointed && !tv() && props.onFocus(true)}
        onFocusOut={() => props.onFocus(false)}
      >
        <View
          style={{
            flexDirection: 'row',
            alignItems: 'center',
            marginHorizontal: props.letterbox ?? 0,
            ...(fullscreenNow()
              ? {
                  paddingTop: 'env(safe-area-inset-top)',
                  paddingLeft: 'env(safe-area-inset-left)',
                  paddingRight: 'env(safe-area-inset-right)',
                }
              : {}),
            pointerEvents: props.shown ? 'box-none' : 'none',
          }}
        >
          <Button
            label={
              fullscreenNow() || playerLayout() === 'fill'
                ? tr('Exit fullscreen')
                : tr('Back')
            }
            icon="arrowLeft"
            iconOnly
            variant="video"
            width={tw()}
            height={bh()}
            iconSize={20}
            onPress={() => (
              props.onShow(),
              fullscreenNow()
                ? props.onFullScreen()
                : playerLayout() === 'fill'
                  ? props.onFill()
                  : back()
            )}
          />
          <If when={!isPhone() || fullscreenNow()}>
            <Button
              label={tr('Home')}
              icon="house"
              iconOnly
              fill
              variant="video"
              width={tw()}
              height={bh()}
              iconSize={20}
              onPress={() => {
                if (fullscreenNow()) props.onFullScreen();
                navigate({name: 'home'});
              }}
            />
          </If>
          <View style={{flex: 1, minWidth: 0, paddingLeft: space.xs}}>
            <Text
              style={{
                color: tint('on-video'),
                fontSize: fullscreenNow() ? type.title : type.body,
                fontWeight: '500',
                numberOfLines: 1,
              }}
            >
              {props.title}
            </Text>
            <If when={fullscreenNow() && props.channel}>
              <Text
                style={{
                  color: tint('on-video', 0.7),
                  fontSize: type.caption,
                  numberOfLines: 1,
                }}
              >
                {props.channel}
              </Text>
            </If>
          </View>
          <If when={!props.failed}>
            <If when={sideButtons() ? props.video : undefined}>
              {video => (
                <View
                  style={{
                    flexDirection: 'row',
                    alignItems: 'center',
                    pointerEvents: props.shown ? 'auto' : 'none',
                  }}
                >
                  <CountButton
                    label={tr('Like')}
                    icon="thumbsUp"
                    count={ratedCount(video().id, 'like', props.likes)}
                    active={account().active && ratingOf(video().id) === 'like'}
                    onPress={() => (props.onShow(), likeFromPlayer(video()))}
                  />
                  <If when={showComments()}>
                    <CountButton
                      label={tr('Comments')}
                      icon="chatCircle"
                      onPress={() => {
                        props.onFullScreen();
                        sideTab.set('comments');
                      }}
                    />
                  </If>
                  <CountButton
                    label={tr('Favorites')}
                    icon="heart"
                    active={contains(FAVORITES, video().id)}
                    onPress={() => (
                      props.onShow(),
                      toggleList(FAVORITES, video())
                    )}
                  />
                  <CountButton
                    label={tr('Share')}
                    icon="share"
                    onPress={() => {
                      props.onShow();
                      void shareLink(
                        `https://www.youtube.com/watch?v=${video().id}`,
                      );
                    }}
                  />
                </View>
              )}
            </If>
            <If when={props.pinned}>
              {status('pushPin', tr('Window pinned on top'))}
            </If>
            <If when={props.audioOnly}>
              {status('headphones', tr('Playing audio only'))}
            </If>
            <If when={props.sleeping}>
              {status('moonStars', tr('Sleep timer on'))}
            </If>
            <If when={!isPhone() && !filling()}>
              <Button
                label={lightsOff() ? tr('Lights on (B)') : tr('Lights off (B)')}
                icon="lightbulb"
                iconOnly
                fill={lightsOff()}
                variant="video"
                active={lightsOff()}
                width={tw()}
                height={bh()}
                iconSize={19}
                onPress={() => (lightsOff.set(!lightsOff()), props.onShow())}
              />
            </If>
            <Button
              label={tr('Cast')}
              icon={castSession().active ? 'airplay' : 'screencast'}
              iconOnly
              variant="video"
              active={castSession().active}
              width={tw()}
              height={bh()}
              iconSize={19}
              waiting={!props.ready}
              onPress={() => (props.onCast(), props.onShow())}
            />
            <If when={!isPhone() || fullscreenNow()}>
              <Button
                label={tr('Picture in picture')}
                icon="browsers"
                iconOnly
                variant="video"
                width={tw()}
                height={bh()}
                iconSize={19}
                waiting={!props.ready}
                onPress={props.onPip}
              />
            </If>
            <Button
              label={tr('More settings')}
              icon="slidersHorizontal"
              iconOnly
              variant="video"
              active={props.moreOpen}
              width={tw()}
              height={bh()}
              iconSize={20}
              waiting={!props.ready}
              onPress={() => (props.onMore(), props.onShow())}
            />
          </If>
        </View>
      </View>
      <If when={!props.failed}>
        <View
          class={moving('transition-transform duration-200')}
          style={{
            position: 'absolute',
            left: 0,
            right: 0,
            bottom: 0,
            translate: props.shown ? '0 0' : '0 120%',
            transitionTimingFunction: BAR_EASE,
            backgroundImage: `linear-gradient(to bottom, transparent, ${SHADE()})`,
            paddingTop: compact() ? space.md : space.lg,
            paddingBottom: compact() ? 2 : filling() ? space.md : space.sm,
            paddingHorizontal: compact()
              ? space.xs
              : filling()
                ? space.lg
                : space.sm,
            pointerEvents: props.shown ? 'auto' : 'none',
          }}
          onMouseEnter={() => ((pointed = true), props.onHover(true))}
          onMouseLeave={() => (
            (pointed = false),
            props.onHover(false),
            props.onShow()
          )}
          // A click presses without focusing: this is the keyboard's focus,
          // but for a slider a pointer has hold of.
          onFocusIn={() => !pointed && !tv() && props.onFocus(true)}
          onFocusOut={() => props.onFocus(false)}
        >
          <View
            style={{
              marginHorizontal: props.letterbox ?? 0,
              ...(fullscreenNow()
                ? {
                    paddingBottom: 'env(safe-area-inset-bottom)',
                    paddingLeft: 'env(safe-area-inset-left)',
                    paddingRight: 'env(safe-area-inset-right)',
                  }
                : {}),
            }}
          >
            <If
              when={compact()}
              else={
                <>
                  <View style={{paddingHorizontal: space.sm}}>{seekBar()}</View>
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
                        height={bh()}
                        iconSize={22}
                        onPress={() => (props.onShow(), props.onNext())}
                      />
                    </If>
                    <If when={!isPhone()}>
                      <VolumeControl
                        width={bw()}
                        height={bh()}
                        volume={props.muted ? 0 : props.volume}
                        waiting={!props.ready}
                        onMute={props.onMute}
                        onChange={props.onVolume}
                        onOpen={props.onVolumeOpen}
                      />
                    </If>
                    <View style={{width: isPhone() ? space.sm : space.xs}} />
                    <If when={props.live} else={timeText()}>
                      <LiveButton
                        behind={props.behind}
                        disabled={!props.ready}
                        onPress={props.onGoLive}
                      />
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
                          position={props.position}
                          onSeek={s => (props.onSeek(s), props.onShow())}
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
                      height={bh()}
                      iconSize={22}
                      waiting={!props.ready}
                      onPress={() => (
                        useDanmaku({enabled: !danmaku().enabled}),
                        props.onShow()
                      )}
                    />
                    <If when={danmaku().enabled && !narrow()}>
                      <Button
                        label={tr('Bullet chat settings')}
                        icon="slidersHorizontal"
                        iconOnly
                        variant="video"
                        active={props.danmakuOpen}
                        width={bw()}
                        height={bh()}
                        iconSize={20}
                        waiting={!props.ready}
                        onPress={() => (props.onDanmakuPanel(), props.onShow())}
                      />
                    </If>
                    {subtitleButtons()}
                    {props.lineControls?.(narrow(), bw())}
                    <If when={!narrow()}>
                      <SpeedMenu
                        value={props.speed}
                        disabled={!props.ready}
                        onChange={props.onSpeed}
                      />
                      <If
                        when={
                          !props.playable
                            ? !props.live
                            : props.playable.qualities.length > 0
                        }
                      >
                        <QualityMenu
                          playable={props.playable}
                          value={props.maxHeight}
                          disabled={!props.ready}
                          onChange={props.onQuality}
                        />
                      </If>
                    </If>
                    <If when={!filling() && !isPhone()}>
                      <If
                        when={
                          playerLayout() === 'theater' &&
                          !theaterPanelOpen() &&
                          props.boxWidth >= THEATER_BESIDE
                        }
                      >
                        <Button
                          label={tr('Expand')}
                          icon="sidebar"
                          iconOnly
                          variant="video"
                          width={bw()}
                          height={bh()}
                          iconSize={20}
                          onPress={() => (
                            theaterPanelOpen.set(true),
                            props.onShow()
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
                        height={bh()}
                        iconSize={22}
                        onPress={() => setTheater(playerLayout() !== 'theater')}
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
                        height={bh()}
                        iconSize={22}
                        onPress={props.onFill}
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
                {props.lineControls?.(true, bw())}
                {fullscreenButton()}
              </View>
            </If>
          </View>
        </View>
      </If>
    </>
  );
}

/** A round button over the picture (`_CircleButton`). */
function CircleButton(props: {
  label: string;
  icon: IconName;
  active: boolean;
  waiting?: boolean;
  focus?: (focus: () => void) => void;
  onPress: () => void;
}) {
  const size = () => (tv() ? TV.focusMin : 40);
  return (
    <View
      style={{
        borderRadius: size() / 2,
        backgroundColor: tint('video', 0.4),
      }}
    >
      <Button
        label={props.label}
        icon={props.icon}
        iconOnly
        variant="video"
        active={props.active}
        waiting={props.waiting}
        width={size()}
        height={40}
        iconSize={22}
        focus={props.focus}
        onPress={props.onPress}
      />
    </View>
  );
}

/** The lock on the picture's left edge, and under it on a phone the lock of
 * the rotation (`_lockColumn`). A TV keeps it inside its safe area. */
export function LockColumn(props: {
  shown: boolean;
  locked: boolean;
  waiting?: boolean;
  /** As the bars': the black bar beside the picture. */
  letterbox?: number;
  rotation?: {locked: boolean; onPress: () => void};
  focus?: (focus: () => void) => void;
  onLock: () => void;
}) {
  return (
    <View
      class={moving('transition-opacity duration-200')}
      style={{
        position: 'absolute',
        left: tv() ? TV.safeX : space.md + (props.letterbox ?? 0),
        paddingLeft: 'env(safe-area-inset-left)',
        top: 0,
        bottom: 0,
        justifyContent: 'center',
        gap: space.md,
        opacity: props.shown ? 1 : 0,
        pointerEvents: props.shown ? 'box-none' : 'none',
      }}
    >
      <CircleButton
        label={props.locked ? tr('Unlock') : tr('Lock')}
        icon={props.locked ? 'lock' : 'lockOpen'}
        active={false}
        waiting={props.waiting}
        focus={props.focus}
        onPress={props.onLock}
      />
      <If when={props.rotation}>
        {rotation => (
          <CircleButton
            label={
              rotation().locked
                ? tr('Rotate with the phone')
                : tr('Lock screen rotation')
            }
            icon={rotation().locked ? 'lockSimple' : 'deviceRotate'}
            active={rotation().locked}
            onPress={rotation().onPress}
          />
        )}
      </If>
    </View>
  );
}

/** The handle on the picture's right edge that opens the learning drawer
 * (lib/ui/learning_drawer.dart `LearningDrawerHandle`), in its place: a
 * narrow dark tab with the cap and a caret, not a button of words. */
export function LearningEdge(props: {
  shown: boolean;
  disabled?: boolean;
  onPress: () => void;
}) {
  return (
    <View
      style={{
        position: 'absolute',
        right: 0,
        top: 0,
        bottom: 0,
        justifyContent: 'center',
        opacity: props.shown ? 1 : 0,
        transform: [{translateX: props.shown ? 0 : 40}],
        transitionTimingFunction: BAR_EASE,
        pointerEvents: props.shown ? 'box-none' : 'none',
      }}
      class={moving('transition-[opacity,transform] duration-200')}
    >
      <Pressable
        look="edge"
        accessibilityLabel={tr('Learning')}
        tip={tr('Learning')}
        hitSlop={slopFor(space.xl + space.sm)}
        disabled={props.disabled}
        onPress={props.onPress}
        style={{
          // A narrow tab: its touch area is wider, not its drawing.
          minWidth: 0,
          alignItems: 'center',
          gap: space.xs,
          paddingHorizontal: tv() ? space.sm : space.xs + 2,
          paddingVertical: tv() ? space.lg : space.md,
          backgroundColor: tint('video', 0.65),
        }}
      >
        <Icon name="graduationCap" size={tv() ? 24 : 20} tone="on-video" />
        <Icon name="caretLeft" size={tv() ? 16 : 12} tone="on-video" />
      </Pressable>
    </View>
  );
}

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
    <View>
      <Button
        label={props.label}
        icon={props.icon}
        iconOnly
        fill={props.active}
        variant="video"
        active={props.active}
        iconSize={24}
        width={52}
        height={44}
        onPress={props.onPress}
      />
      <If when={props.count}>
        <Text
          style={{
            position: 'absolute',
            left: 30,
            top: 0,
            color: tint('on-video'),
            fontSize: type.small,
            fontWeight: '600',
            pointerEvents: 'none',
          }}
        >
          {props.count}
        </Text>
      </If>
    </View>
  );
}

/** The live stream's way back to its newest moment (lib/ui/player_controls_bottom.dart
 * `_LiveButton`): a red dot while at the edge, grey and "Back to live" once
 * behind it. */
function LiveButton(props: {
  behind: boolean;
  disabled?: boolean;
  onPress: () => void;
}) {
  return (
    <Pressable
      look="video"
      accessibilityLabel={tr('Jump to the newest moment (End)')}
      tip={tr('Jump to the newest moment (End)')}
      disabled={props.disabled}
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

/** How long a press of the mute button keeps the volume slider open, ms. */
const VOLUME_TAPPED = 4000;
/** How long the slider takes to open and to fold (`Ease.fade`), ms. */
const VOLUME_OPENS = 200;

/** The mute button with the volume slider opening beside it
 * (lib/ui/player_controls_bottom.dart `_VolumeControl`): while the pointer
 * is over them or drags it, while the keyboard focus is in them, and for a
 * while after a press of the button. Shut, the slider takes no room but
 * stays for the keyboard and screen readers. */
function VolumeControl(props: {
  width: number;
  height: number;
  /** 0 while muted. */
  volume: number;
  waiting: boolean;
  onMute: () => void;
  onChange: (value: number) => void;
  onOpen: (open: boolean) => void;
}) {
  const hovered = signal(false);
  const focused = signal(false);
  const tapped = signal(false);
  const dragged = signal(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let reported = false;
  const open = () => hovered() || focused() || tapped() || dragged();
  const change = (part: typeof hovered, on: boolean) => {
    part.set(on);
    const now = open();
    if (now === reported) return;
    reported = now;
    // The slider opens and folds (`AnimatedSize`).
    expanding(VOLUME_OPENS, EASE_OUT_CUBIC_POINTS);
    props.onOpen(now);
  };
  cleanup(() => {
    if (timer) clearTimeout(timer);
    if (reported) props.onOpen(false);
  });
  const press = () => {
    props.onMute();
    if (timer) clearTimeout(timer);
    timer = setTimeout(() => change(tapped, false), VOLUME_TAPPED);
    change(tapped, true);
  };
  return (
    <View
      style={{flexDirection: 'row', alignItems: 'center'}}
      onMouseEnter={() => change(hovered, true)}
      onMouseLeave={() => change(hovered, false)}
      // Only the keyboard's focus counts: a click or a tap brings one too.
      onFocusIn={() =>
        !hovered() && !dragged() && !tapped() && change(focused, true)
      }
      onFocusOut={() => change(focused, false)}
      onTouchStartCapture={() => change(dragged, true)}
      onTouchEndCapture={() => change(dragged, false)}
      onTouchCancelCapture={() => change(dragged, false)}
    >
      <Button
        label={props.volume === 0 ? tr('Unmute (M)') : tr('Mute (M)')}
        icon={
          props.volume === 0
            ? 'speakerSlash'
            : props.volume < 50
              ? 'speakerLow'
              : 'speakerHigh'
        }
        iconOnly
        fill
        variant="video"
        width={props.width}
        height={props.height}
        iconSize={22}
        waiting={props.waiting}
        onPress={press}
      />
      <View
        testID="volume"
        style={{
          width: open() ? 96 : 0,
          height: touchFirst ? pressTarget : 20,
          justifyContent: 'center',
          overflow: 'hidden',
        }}
      >
        <VideoSlider
          label={tr('Player volume')}
          value={props.volume}
          max={volumeMax()}
          disabled={props.waiting}
          onChange={props.onChange}
        />
      </View>
    </View>
  );
}

/** The height marked in a menu of [qualities] with the limit at [limit]: the
 * tallest within it, as the video may not come in the one chosen; 0 for
 * Auto, also while Auto was lowered for dropping frames. */
export function markedQuality(
  limit: number,
  qualities: readonly {height: number}[],
): number {
  if (limit === 0 || limit === droppedCap()) return 0;
  const heights = qualities.map(q => q.height);
  const within = heights.filter(h => h <= limit);
  return within.length > 0 ? Math.max(...within) : limit;
}

/** The quality menu (lib/ui/player_controls_bottom.dart `_qualityMenu`):
 * Auto, then the heights the video has here; it shows the height playing. */
function QualityMenu(props: {
  playable?: Playable;
  value: number;
  disabled?: boolean;
  onChange: (height: number) => void;
}) {
  const items = () => [
    {value: '0', title: tr('Auto')},
    ...(props.playable?.qualities ?? []).map(q => ({
      value: String(q.height),
      title: q.label,
    })),
  ];
  const shown = () => {
    const height = props.playable?.height ?? 0;
    return (
      props.playable?.qualities.find(q => q.height === height)?.label ??
      (height > 0 ? `${height}P` : tr('Auto'))
    );
  };
  return (
    <VideoSelect
      label={tr('Quality')}
      disabled={props.disabled}
      items={items()}
      value={String(
        markedQuality(props.value, props.playable?.qualities ?? []),
      )}
      onChange={value => props.onChange(Number(value))}
      tight
      style={{height: fingers() ? 44 : 34}}
    >
      <Text
        class="text-on-video"
        style={{fontSize: type.caption, fontWeight: '500'}}
      >
        {shown()}
      </Text>
    </VideoSelect>
  );
}

/** The speed menu: "1X", "1.5X" (lib/ui/player_controls_bottom.dart `_speedMenu`). */
function SpeedMenu(props: {
  value: number;
  disabled?: boolean;
  onChange: (value: number) => void;
}) {
  const label = (speed: number) => `${Number(speed.toFixed(2))}X`;
  return (
    <VideoSelect
      label={tr('Speed')}
      disabled={props.disabled}
      items={(speeds().includes(props.value)
        ? speeds()
        : [...speeds(), props.value].sort((a, b) => a - b)
      ).map(s => ({value: String(s), title: label(s)}))}
      value={String(props.value)}
      onChange={value => value && props.onChange(Number(value))}
      tight
      style={{height: fingers() ? 44 : 34}}
    >
      <Text
        class="text-on-video"
        style={{fontSize: type.caption, fontWeight: '500'}}
      >
        {label(props.value)}
      </Text>
    </VideoSelect>
  );
}
