// The player's bars while its video is fetched or could not be: the way
// back, the title and the controls that need no video, so the page looks
// like the player it becomes (lib/ui/player_controls.dart).

import {cleanup, effect, Text, View} from 'nsh';
import {currentWindow} from 'nsh/desktop';
import {tr} from '../app/l10n';
import {back, navigate, playerLayout} from '../app/nav';
import {isPhone, touchFirst} from '../app/form';
import {tv} from '../app/tv';
import {Button, space, tint, type, VideoSeekBar} from '../ui';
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
  title: string;
  channel: string;
  live: boolean;
  /** The video could not be opened: only the way out is offered. */
  failed: boolean;
  hasNext: boolean;
  onNext: () => void;
}) {
  const win = currentWindow();
  const fullscreenNow = () => win.state()?.mode === 'fullScreen';
  const fill = () => {
    const on = playerLayout() !== 'fill';
    playerLayout.set(on ? 'fill' : 'normal');
    if (!on) win.setMode('normal');
  };
  const fullScreen = () => {
    const on = !fullscreenNow();
    win.setMode(on ? 'fullScreen' : 'normal');
    playerLayout.set(on ? 'fill' : 'normal');
  };
  const compact = () => isPhone() && !fullscreenNow();
  const bw = () => (isPhone() ? 48 : 36);
  /** A button of the bars. */
  const control = (
    label: string,
    icon: Parameters<typeof Button>[0]['icon'],
    onPress: () => void,
    disabled?: boolean,
  ) => (
    <Button
      label={label}
      icon={icon}
      iconOnly
      variant="video"
      width={bw()}
      iconSize={22}
      disabled={disabled}
      onPress={onPress}
    />
  );
  const seekBar = () => (
    <VideoSeekBar
      label={tr('Position')}
      position={0}
      buffered={0}
      length={0}
      onSeek={IDLE}
    />
  );
  const time = () => (
    <Text
      class="font-mono"
      style={{
        color: tint('on-video'),
        fontSize: compact() ? type.caption : type.menu,
        fontVariant: ['tabular-nums'],
        paddingHorizontal: space.sm,
      }}
    >
      0:00 / 0:00
    </Text>
  );
  const bars = () => (
    <>
      <View
        style={{
          position: 'absolute',
          left: 0,
          right: 0,
          top: 0,
          flexDirection: 'row',
          alignItems: 'center',
          paddingHorizontal: space.sm,
          paddingTop: space.xs,
          paddingBottom: space.xl,
          backgroundImage: `linear-gradient(to top, transparent, ${tint('video', 0.75)})`,
        }}
      >
        {control(
          fullscreenNow() ? tr('Exit fullscreen') : tr('Back'),
          'arrowLeft',
          () => (fullscreenNow() ? fullScreen() : void back()),
        )}
        <If when={!isPhone() || fullscreenNow()}>
          {control(tr('Home'), 'house', () => navigate({name: 'home'}))}
        </If>
        <Text
          style={{
            flex: 1,
            color: tint('on-video'),
            fontSize: type.body,
            fontWeight: '500',
            numberOfLines: 1,
            paddingLeft: space.sm,
          }}
        >
          {props.title}
        </Text>
      </View>
      <If when={!props.failed}>
        <View
          style={{
            position: 'absolute',
            left: 0,
            right: 0,
            bottom: 0,
            paddingTop: space.md,
            paddingBottom: space.xs,
            paddingHorizontal: space.sm,
            backgroundImage: `linear-gradient(to bottom, transparent, ${tint('video', 0.75)})`,
          }}
        >
          <If when={!compact()}>
            <View style={{paddingHorizontal: space.sm}}>{seekBar()}</View>
          </If>
          <View style={{flexDirection: 'row', alignItems: 'center'}}>
            {control(tr('Play (Space)'), 'playFill', IDLE, true)}
            <If
              when={!compact()}
              else={<View style={{flex: 1}}>{seekBar()}</View>}
            >
              <If when={props.hasNext}>
                {control(tr('Next (Shift+N)'), 'skipForward', props.onNext)}
              </If>
            </If>
            {time()}
            <If when={!compact()}>
              <View style={{flex: 1}} />
              <If when={!isPhone()}>
                {control(tr('Theater mode (T)'), 'frameCorners', () =>
                  playerLayout.set(
                    playerLayout() === 'theater' ? 'normal' : 'theater',
                  ),
                )}
              </If>
              <If when={!touchFirst}>
                {control(tr('Fill the window (W)'), 'arrowsOutSimple', fill)}
              </If>
            </If>
            {control(tr('Fullscreen (F)'), 'cornersOut', fullScreen)}
          </View>
        </View>
      </If>
    </>
  );
  let focusPlay: () => void = IDLE;
  // A TV's remote waits on Play, as over the player.
  effect(() => {
    if (!tv()) return;
    const first = setTimeout(() => focusPlay(), 300);
    cleanup(() => clearTimeout(first));
  });
  return (
    <If when={tv() && !props.failed} else={bars()}>
      <TvBars
        shown
        title={props.title}
        channel={props.channel}
        playing={false}
        live={props.live}
        position={0}
        buffered={0}
        length={0}
        time="0:00 / 0:00"
        marks={[]}
        hasNext={props.hasNext}
        danmaku={false}
        speed={NO_CHOICE}
        quality={NO_CHOICE}
        subtitles={NO_CHOICE}
        onToggle={IDLE}
        onNext={props.onNext}
        onSeek={IDLE}
        onDanmaku={IDLE}
        onMore={IDLE}
        onShow={IDLE}
        focusPlay={focus => (focusPlay = focus)}
      />
    </If>
  );
}
