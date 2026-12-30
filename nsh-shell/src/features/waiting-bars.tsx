// The player's bars while its video is fetched or could not be: the way
// back, the title and the controls that need no video, so the page looks
// like the player it becomes (lib/ui/player_controls.dart).

import {cleanup, effect} from 'nsh';
import {currentWindow} from 'nsh/desktop';
import {type VideoSummary} from 'lumtub-native';
import {channelChoice, sessionVolume} from '../app/channel-playback';
import {framedLayout, isFullScreen, playerLayout} from '../app/nav';
import {defaultSpeed, defaultVolume, learningMode} from '../app/preferences';
import {tv} from '../app/tv';
import {LearningEdge, LockColumn, PlayerBars} from './player-bars';
import {type TvChoice, TvBars} from './player-tv';

/** Nothing to choose yet. */
const NO_CHOICE = (): TvChoice => ({
  title: '',
  rows: [],
  current: 0,
  onPick: () => undefined,
});
const IDLE = () => undefined;

export function WaitingBars(props: {
  id: string;
  video?: VideoSummary;
  likes?: number | null;
  channelKey: string;
  boxWidth: number;
  title: string;
  channel: string;
  live: boolean;
  /** The video could not be opened: only the way out is offered. */
  failed: boolean;
  hasNext: boolean;
  onNext: () => void;
}) {
  const win = currentWindow();
  const fill = () => {
    const on = playerLayout() !== 'fill';
    playerLayout.set(on ? 'fill' : framedLayout());
    if (!on) win.setMode('normal');
  };
  const fullScreen = () => {
    const on = !isFullScreen(win.state()?.mode);
    win.setMode(on ? 'fullScreen' : 'normal');
    playerLayout.set(on ? 'fill' : framedLayout());
  };
  const lock = () => (
    <If when={!props.failed && (tv() || isFullScreen(win.state()?.mode))}>
      <LockColumn shown locked={false} waiting onLock={IDLE} />
    </If>
  );
  const bars = () => (
    <>
      <PlayerBars
        ready={false}
        shown
        failed={props.failed}
        id={props.id}
        title={props.title}
        channel={props.channel}
        live={props.live}
        video={props.video}
        likes={props.likes}
        boxWidth={props.boxWidth}
        playing={false}
        position={0}
        buffered={0}
        length={0}
        time="0:00"
        total="0:00"
        chapters={[]}
        hasNext={props.hasNext}
        muted={false}
        volume={volumeNow()}
        speed={speedNow()}
        maxHeight={0}
        behind={false}
        subtitle={-1}
        second={-1}
        captionsOpen={false}
        listOpen={false}
        danmakuOpen={false}
        moreOpen={false}
        pinned={false}
        audioOnly={false}
        sleeping={false}
        onShow={IDLE}
        onHover={IDLE}
        onFocus={IDLE}
        onToggle={IDLE}
        onNext={props.onNext}
        onSeek={IDLE}
        onMute={IDLE}
        onVolume={IDLE}
        onVolumeOpen={IDLE}
        onSpeed={IDLE}
        onQuality={IDLE}
        onGoLive={IDLE}
        onCaptions={IDLE}
        onList={IDLE}
        onDanmakuPanel={IDLE}
        onMore={IDLE}
        onCast={IDLE}
        onPip={IDLE}
        onFill={fill}
        onFullScreen={fullScreen}
      />
      <If when={!props.failed && !props.live && learningMode()}>
        <LearningEdge shown disabled onPress={IDLE} />
      </If>
      {lock()}
    </>
  );
  // What the player will open with: Settings', or the channel's own.
  const chosen = () => channelChoice(props.channelKey);
  const volumeNow = () =>
    chosen()?.volume ?? sessionVolume() ?? defaultVolume();
  const speedNow = () => chosen()?.rate ?? defaultSpeed();
  let focusPlay: () => void = IDLE;
  // A TV's remote waits on Play, as over the player.
  effect(() => {
    if (!tv()) return;
    const first = setTimeout(() => focusPlay(), 300);
    cleanup(() => clearTimeout(first));
  });
  return (
    <If when={tv() && !props.failed} else={bars()}>
      <>
        <TvBars
          shown
          title={props.title}
          channel={props.channel}
          playing={false}
          live={props.live}
          behind={false}
          position={0}
          buffered={0}
          length={0}
          time="0:00 / 0:00"
          marks={[]}
          hasNext={props.hasNext}
          danmaku={false}
          speed={NO_CHOICE}
          quality={NO_CHOICE}
          onSubtitles={IDLE}
          onToggle={IDLE}
          onNext={props.onNext}
          onSeek={IDLE}
          onGoLive={IDLE}
          onDanmaku={IDLE}
          onMore={IDLE}
          onShow={IDLE}
          focusPlay={focus => (focusPlay = focus)}
        />
        {lock()}
      </>
    </If>
  );
}
