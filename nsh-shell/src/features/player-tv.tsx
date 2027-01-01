// The player's bars on a TV (lib/ui/player_controls_tv.dart), read from
// across the room and worked with a remote: the title large at the top with
// nothing to press there, and one row of large round buttons under the
// progress bar. A remote has its own volume, Back and power keys, so the
// bars drop those, along with the window's buttons.

import {Scroll, signal, Text, token, View} from 'nsh';
import {tr} from '../app/l10n';
import {tvPress, tvStop, TV} from '../app/tv';
import {
  display,
  Icon,
  type IconName,
  Modal,
  moving,
  space,
  Tap,
  tint,
  type,
  VideoSeekBar,
  type SeekPreview,
  type SeekSegment,
} from '../ui';
import {BAR_EASE} from './player-bars';

/** The shade under the bars, as over the desktop's. */
const SHADE = () => tint('video', 0.75);

/** A round button of the bar. Focus fills it white and names it
 * underneath, as the remote has no pointer to show a tooltip. */
function TvButton(props: {
  icon: IconName;
  label: string;
  onPress: () => void;
  /** Hears it take the remote's focus. */
  onFocused: () => void;
  /** Gives the caller its focus. */
  focus?: (focus: () => void) => void;
}) {
  const stop = tvStop({onFocused: props.onFocused});
  const press = tvPress();
  props.focus?.(stop.focus);
  return (
    <View style={{width: TV.focusMin + space.lg, alignItems: 'center'}}>
      <View
        {...stop.props}
        {...press.props}
        role="button"
        accessibilityLabel={props.label}
        onPress={props.onPress}
        class={moving('transition duration-200')}
        style={{
          width: TV.focusMin,
          height: TV.focusMin,
          borderRadius: TV.focusMin / 2,
          alignItems: 'center',
          justifyContent: 'center',
          backgroundColor: stop.focused()
            ? tint('on-video')
            : tint('on-video', 0.2),
          transform: [
            {
              scale: press.held()
                ? TV.pressScale
                : stop.focused()
                  ? TV.focusScale
                  : 1,
            },
          ],
          opacity: press.held() ? TV.pressOpacity : 1,
        }}
      >
        <Icon
          name={props.icon}
          size={26}
          fill
          color={stop.focused() ? tint('video') : tint('on-video')}
        />
      </View>
      <Text
        style={{
          marginTop: space.xs,
          color: tint('on-video'),
          fontSize: type.caption,
          opacity: stop.focused() ? 1 : 0,
          numberOfLines: 1,
        }}
      >
        {props.label}
      </Text>
    </View>
  );
}

/** A choice of the bar (speed, quality) as a sheet of rows as
 * tall as the TV's focus, not a small menu (docs/TV.md section 4). */
export interface TvChoice {
  title: string;
  rows: {label: string; value: number}[];
  current: number;
  onPick: (value: number) => void;
}

export function TvBars(props: {
  shown: boolean;
  title: string;
  channel: string;
  playing: boolean;
  live: boolean;
  /** A live stream plays behind its newest moment. */
  behind: boolean;
  position: number;
  buffered: number;
  length: number;
  time: string;
  marks: number[];
  /** As the seek bar's: coloured stretches, "most replayed", the preview. */
  segments?: SeekSegment[];
  heat?: string;
  preview?: SeekPreview;
  labelOf?: (seconds: number) => string;
  hasNext: boolean;
  danmaku: boolean;
  speed: () => TvChoice;
  quality: () => TvChoice;
  onSubtitles: () => void;
  onToggle: () => void;
  onNext: () => void;
  onGoLive: () => void;
  onSeek: (seconds: number) => void;
  onDanmaku: () => void;
  onMore: () => void;
  /** Shows the bars for their time again. */
  onShow: () => void;
  /** Gives the caller the play button's focus. */
  focusPlay: (focus: () => void) => void;
}) {
  const choice = signal<TvChoice | null>(null);
  const pick = (open: () => TvChoice) => () => (
    choice.set(open()),
    props.onShow()
  );
  return (
    <>
      <View
        class={moving('transition-transform duration-200')}
        style={{
          position: 'absolute',
          left: 0,
          right: 0,
          top: 0,
          translate: props.shown ? '0 0' : '0 -100%',
          transitionTimingFunction: BAR_EASE,
          backgroundImage: `linear-gradient(to top, transparent, ${SHADE()})`,
          paddingHorizontal: TV.safeX,
          paddingTop: TV.safeY,
          paddingBottom: space.xl,
          pointerEvents: 'none',
        }}
      >
        <Text
          style={{
            color: tint('on-video'),
            fontSize: display.sm,
            fontWeight: '700',
            lineHeight: 36,
            numberOfLines: 2,
          }}
        >
          {props.title}
        </Text>
        <If when={props.channel}>
          <Text
            style={{
              marginTop: space.xs,
              color: tint('on-video', 0.7),
              fontSize: type.title,
              fontWeight: '600',
              numberOfLines: 1,
            }}
          >
            {props.channel}
          </Text>
        </If>
      </View>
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
          paddingHorizontal: TV.safeX,
          // The buttons stand where the Flutter app's do.
          paddingBottom: TV.safeY + 3,
          paddingTop: space.xl,
          gap: space.sm,
        }}
      >
        <View>
          <VideoSeekBar
            label={tr('Playback progress')}
            position={props.position}
            buffered={props.buffered}
            length={props.length}
            marks={props.marks}
            segments={props.segments}
            heat={props.heat}
            preview={props.preview}
            labelOf={props.labelOf}
            onSeek={props.onSeek}
          />
          <Text
            class="font-mono"
            style={{
              color: tint('on-video'),
              fontSize: type.body,
              fontVariant: ['tabular-nums'],
            }}
          >
            {props.live ? tr('Live now') : props.time}
          </Text>
        </View>
        <View style={{flexDirection: 'row', alignItems: 'flex-start'}}>
          <TvButton
            icon={props.playing ? 'pauseFill' : 'playFill'}
            label={props.playing ? tr('Pause') : tr('Play')}
            onPress={() => (props.onToggle(), props.onShow())}
            onFocused={props.onShow}
            focus={props.focusPlay}
          />
          <If when={props.hasNext}>
            <TvButton
              icon="skipForward"
              label={tr('Next')}
              onPress={() => (props.onNext(), props.onShow())}
              onFocused={props.onShow}
            />
          </If>
          <If when={props.live}>
            <TvButton
              icon="broadcast"
              label={props.behind ? tr('Back to live') : tr('Live')}
              onPress={() => (props.onGoLive(), props.onShow())}
              onFocused={props.onShow}
            />
          </If>
          <TvButton
            icon="closedCaptioning"
            label={tr('Subtitles')}
            onPress={props.onSubtitles}
            onFocused={props.onShow}
          />
          <TvButton
            icon={props.danmaku ? 'chats' : 'chatCircleSlash'}
            label={
              props.danmaku
                ? tr('Turn off bullet chat')
                : tr('Turn on bullet chat')
            }
            onPress={() => (props.onDanmaku(), props.onShow())}
            onFocused={props.onShow}
          />
          <TvButton
            icon="speedometer"
            label={tr('Speed')}
            onPress={pick(props.speed)}
            onFocused={props.onShow}
          />
          <If when={!props.live}>
            <TvButton
              icon="highDefinition"
              label={tr('Quality')}
              onPress={pick(props.quality)}
              onFocused={props.onShow}
            />
          </If>
          <TvButton
            icon="slidersHorizontal"
            label={tr('More settings')}
            onPress={() => (props.onMore(), props.onShow())}
            onFocused={props.onShow}
          />
        </View>
      </View>
      <Modal
        open={choice() !== null}
        title={choice()?.title ?? ''}
        onClose={() => choice.set(null)}
        width={480}
      >
        <Scroll style={{flexShrink: 1}} contentStyle={{gap: 2}}>
          <Each of={choice()?.rows ?? []}>
            {row => (
              <Tap
                label={row().label}
                selected={row().value === choice()?.current}
                onPress={() => {
                  choice()?.onPick(row().value);
                  choice.set(null);
                }}
              >
                <View
                  style={{
                    flexDirection: 'row',
                    alignItems: 'center',
                    gap: space.sm,
                  }}
                >
                  <Text
                    class="text-popover-foreground"
                    style={{flex: 1, fontSize: type.title}}
                  >
                    {row().label}
                  </Text>
                  <If when={row().value === choice()?.current}>
                    <Icon
                      name="check"
                      size={20}
                      color={token('popover-foreground')}
                    />
                  </If>
                </View>
              </Tap>
            )}
          </Each>
        </Scroll>
      </Modal>
    </>
  );
}
