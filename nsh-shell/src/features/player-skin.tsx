import {
  cleanup,
  colorScheme,
  effect,
  Image,
  type ImageAsset,
  type JSX,
  signal,
  Text,
  token,
  type TextStyle,
  untracked,
  type ViewStyle,
  View,
  screenReaderEnabled,
} from 'nsh';
import {Button, Slider} from 'nsh/base';
import {type SkinPlayer, Skins} from 'lumtub-native';
import {skin, warmNow} from '../app/appearance';
import {clock, clockAt} from '../app/clock';
import {tr} from '../app/l10n';
import {lowResource} from '../app/looks';
import {tip} from '../ui/Tip';
import {Dark} from '../ui/Dark';
import {drawing, forgetDrawing} from '../ui/drawing';
import {Icon} from '../ui/Icon';
import {shadowRoom} from '../ui/shadow-room';
import {skinRevision, skinSurface} from '../ui/Surface';
import {motionReduced} from '../ui/tokens';

/** The frame's room round the picture and the display (`SkinBox`). */
const FRAME_PADDING = 10;
/** How far the deck's and its buttons' pictures reach past their box. */
const BLEED = 12;
/** The meter: 20 frames a second, 14 bars of 9 rows in 84 × 36. */
const FRAME_MS = 50;
const BARS = 14;
const ROWS = 9;
const METER = {width: 84, height: 36};
const MARQUEE_GAP = 48;

let playerKey = '';
let playerValue: SkinPlayer | null = null;

/** What the skin puts under the picture; none without a skin. */
function skinPlayer(): SkinPlayer | null {
  const dark = colorScheme() === 'dark';
  const key = `${skin()}|${skinRevision()}|${dark}|${warmNow()}`;
  if (key !== playerKey) {
    playerKey = key;
    playerValue = Skins.player(skin(), dark);
  }
  return playerValue;
}

/** The room a skin's frame takes at each side of the picture. */
export function skinFrameInset(): number {
  return skinPlayer()?.framed ? FRAME_PADDING : 0;
}

const pictures = new Map<string, ImageAsset | null>();
const MAX_PICTURES = 64;

/** `Skins.playerPicture` as a picture, the newest ones kept. */
function picture(part: string, width = 0): ImageAsset | null {
  const dark = colorScheme() === 'dark';
  const key = `${skin()}|${skinRevision()}|${dark}|${warmNow()}|${part}|${width}`;
  let made = pictures.get(key);
  if (made === undefined) {
    made = drawing(Skins.playerPicture(skin(), part, dark, width));
    if (pictures.size >= MAX_PICTURES) {
      const [oldest, drawn] = pictures.entries().next().value!;
      pictures.delete(oldest);
      forgetDrawing(drawn);
    }
    pictures.set(key, made);
  }
  return made;
}

function Drawn(props: {
  src: ImageAsset | null;
  left: number;
  top: number;
  width: number;
  height: number;
}) {
  return (
    <Image
      src={props.src ?? ''}
      accessible={false}
      style={{
        position: 'absolute',
        left: props.left,
        top: props.top,
        width: props.width,
        height: props.height,
        // Each picture is made at its box's size. At its own size a phone
        // decodes it at the screen's scale; covering the box, a wide one is
        // decoded many times larger and, with a blur, refused as too big.
        objectFit: 'none',
        pointerEvents: 'none',
      }}
    />
  );
}

export interface PlayingNow {
  title: string;
  channel: string;
  playing: boolean;
  position: number;
  length: number;
  volume: number;
  onToggle: () => void;
  onSeek: (seconds: number) => void;
}

/** A round gel button of the deck. */
function GelButton(props: {
  kind: string;
  size: number;
  label: string;
  onPress: () => void;
}) {
  const hover = signal(false);
  const down = signal(false);
  const part = () =>
    down()
      ? `${props.kind}:pressed`
      : hover()
        ? `${props.kind}:hover`
        : props.kind;
  return (
    <Button
      accessibilityLabel={props.label}
      tooltip={tip(props.label)}
      class="rounded-full focus-visible:ring-2 focus-visible:ring-ring"
      style={{width: props.size, height: props.size}}
      onPress={() => props.onPress()}
      onPressDown={() => down.set(true)}
      onPressUp={() => down.set(false)}
      onMouseEnter={() => hover.set(true)}
      onMouseLeave={() => {
        hover.set(false);
        down.set(false);
      }}
    >
      <Drawn
        src={picture(part())}
        left={-BLEED}
        top={-BLEED}
        width={props.size + BLEED * 2}
        height={props.size + BLEED * 2}
      />
    </Button>
  );
}

/** The player body under the picture (lib/ui/skin_deck.dart). */
function Deck(props: PlayingNow & {look: SkinPlayer}) {
  const width = signal(0);
  const groove = signal(0);
  const dragging = signal<number | null>(null);
  const at = () => dragging() ?? props.position;
  const time = () => `${clockAt(at())} / ${clockAt(props.length)}`;
  const share = () =>
    props.length > 0 ? Math.min(1, Math.max(0, at() / props.length)) : 0;
  const jump = (seconds: number) => {
    const to = Math.max(0, props.position + seconds);
    props.onSeek(props.length > 0 ? Math.min(to, props.length) : to);
  };
  const narrow = () => width() < 520;
  const screen = () => Math.round(groove());
  const knob = () => Math.max(6, Math.min(share() * groove(), groove() - 6));
  return (
    <View
      style={{marginTop: 10, height: props.look.height}}
      onLayout={e => width.set(Math.round(e.bounds.size.width))}
    >
      {width() > 0 && (
        <Drawn
          src={picture('body', width())}
          left={-BLEED}
          top={-BLEED}
          width={width() + BLEED * 2}
          height={props.look.height + BLEED * 2}
        />
      )}
      <View
        style={{
          flex: 1,
          flexDirection: 'row',
          alignItems: 'center',
          paddingLeft: props.look.ends,
          paddingRight: props.look.ends,
          paddingTop: props.look.top,
          paddingBottom: props.look.bottom,
        }}
      >
        <GelButton
          kind="back"
          size={props.look.small}
          label={tr('Back {0} s', 10)}
          onPress={() => jump(-10)}
        />
        <View style={{width: 6}} />
        <GelButton
          kind={props.playing ? 'pause' : 'play'}
          size={props.look.play}
          label={props.playing ? tr('Pause (Space)') : tr('Play (Space)')}
          onPress={() => props.onToggle()}
        />
        <View style={{width: 6}} />
        <GelButton
          kind="forward"
          size={props.look.small}
          label={tr('Forward {0} s', 10)}
          onPress={() => jump(10)}
        />
        <View style={{width: 12}} />
        <View style={{flex: 1, justifyContent: 'center', gap: 7}}>
          <View
            style={{height: 24, flexDirection: 'row', alignItems: 'center'}}
            onLayout={e => groove.set(Math.round(e.bounds.size.width))}
          >
            {groove() > 0 && (
              <Drawn
                src={picture('screen', screen())}
                left={-1}
                top={-1}
                width={screen() + 2}
                height={26}
              />
            )}
            <Text
              style={{
                marginLeft: 10,
                color: props.look.screenText,
                fontSize: 13,
                fontWeight: '600',
                fontVariant: ['tabular-nums'],
              }}
            >
              {time()}
            </Text>
            <Text
              style={{
                flex: 1,
                marginLeft: 12,
                marginRight: 10,
                color: props.look.screenText,
                fontSize: 13,
                fontWeight: '500',
                numberOfLines: 1,
              }}
            >
              {narrow() ? '' : props.title}
            </Text>
          </View>
          <View style={{height: 16}}>
            {groove() > 0 && (
              <>
                <Drawn
                  src={picture('groove', screen())}
                  left={0}
                  top={0}
                  width={screen()}
                  height={16}
                />
                <View
                  accessible={false}
                  style={{
                    position: 'absolute',
                    left: 0,
                    top: 0,
                    height: 16,
                    width: share() * groove(),
                    overflow: 'hidden',
                    pointerEvents: 'none',
                  }}
                >
                  <Drawn
                    src={picture('fill', screen())}
                    left={0}
                    top={0}
                    width={screen()}
                    height={16}
                  />
                </View>
                <Drawn
                  src={picture('knob')}
                  left={knob() - 8}
                  top={0}
                  width={16}
                  height={16}
                />
              </>
            )}
            <Slider
              accessibilityLabel={tr('Playback progress')}
              value={Math.min(at(), Math.max(props.length, 1))}
              min={0}
              max={Math.max(props.length, 1)}
              step={screenReaderEnabled() ? 10 : 1}
              disabled={props.length <= 0}
              onChange={e =>
                dragging.set(Array.isArray(e.value) ? e.value[0] : e.value)
              }
              onChangeEnd={e => {
                dragging.set(null);
                props.onSeek(Array.isArray(e.value) ? e.value[0] : e.value);
              }}
              style={{height: 16}}
              trackClass="h-4 justify-center"
              indicatorClass="h-1.5 bg-transparent"
              rangeClass="bg-transparent"
              thumbClass="w-3 h-3 rounded-full bg-transparent focus-visible:outline-2 focus-visible:outline-ring"
            />
          </View>
        </View>
      </View>
    </View>
  );
}

/** [text] in one line; too long and moving, it runs past from right to
 * left, looping. */
function Marquee(props: {
  text: string;
  offset: number | null;
  style: TextStyle;
}) {
  const room = signal(0);
  const natural = signal(0);
  const runs = () => props.offset !== null && natural() > room();
  const shift = () =>
    runs() ? -((props.offset ?? 0) % (natural() + MARQUEE_GAP)) : 0;
  return (
    <View
      style={{overflow: 'hidden', height: 20}}
      onLayout={e => room.set(e.bounds.size.width)}
    >
      <View
        accessible={false}
        style={{
          position: 'absolute',
          width: 8192,
          alignItems: 'flex-start',
          opacity: 0,
        }}
      >
        <Text
          onLayout={e => natural.set(e.bounds.size.width)}
          style={{...props.style, numberOfLines: 1}}
        >
          {props.text}
        </Text>
      </View>
      {runs() ? (
        <View
          style={{
            flexDirection: 'row',
            width: natural() * 2 + MARQUEE_GAP,
            gap: MARQUEE_GAP,
            transform: [{translateX: shift()}],
          }}
        >
          <Text style={{...props.style, numberOfLines: 1}}>{props.text}</Text>
          <Text accessible={false} style={{...props.style, numberOfLines: 1}}>
            {props.text}
          </Text>
        </View>
      ) : (
        <Text style={{...props.style, numberOfLines: 1}}>{props.text}</Text>
      )}
    </View>
  );
}

/** The display of the late-90s media players (lib/ui/skin_lcd.dart): the
 * time, the title scrolling past and a level meter that follows play,
 * pause and the volume (a decoration, not an analysis of the sound). */
function Lcd(props: PlayingNow & {look: SkinPlayer}) {
  const surface = skinSurface(() => 'playerLcd');
  const still = () => lowResource() || motionReduced();
  const levels = signal<number[]>(Array(BARS).fill(0));
  const offset = signal(0);
  const targets = Array<number>(BARS).fill(0);
  const busy = () => props.playing || levels().some(l => l > 0.01);
  const moving = () => !still() && busy();
  const tick = () => {
    const volume = Math.min(1, Math.max(0, props.volume / 100));
    const next = levels().map((level, i) => {
      if (Math.random() < 0.35) {
        // Lower bands sit higher, as music usually does.
        const band = 1 - (i / BARS) * 0.55;
        targets[i] = props.playing
          ? (0.25 + Math.random() * 0.75) * band * volume
          : 0;
      }
      const target = props.playing ? targets[i] : 0;
      return level + (target - level) * (target > level ? 0.6 : 0.25);
    });
    levels.set(next);
    offset.set(offset() + (FRAME_MS / 1000) * 36);
  };
  const running = signal(false);
  effect(() => {
    const on = moving();
    untracked(() => running.set(on));
  });
  effect(() => {
    if (!running()) return;
    const timer = setInterval(() => untracked(tick), FRAME_MS);
    cleanup(() => clearInterval(timer));
  });
  const glow = () =>
    still() ? undefined : [{x: 0, y: 0, blur: 6, color: props.look.lcdGlow}];
  const face = (size: number): TextStyle => ({
    color: props.look.lcdText,
    fontFamily: props.look.lcdFont,
    fontSize: size,
    lineHeight: size * 1.1,
    textShadow: glow(),
  });
  const step = METER.width / BARS;
  return (
    <View
      style={{
        height: 56,
        marginTop: 8,
        flexDirection: 'row',
        alignItems: 'center',
        paddingHorizontal: 12,
        paddingVertical: 6,
        borderRadius: 6,
        ...surface.style(),
      }}
      onLayout={e => surface.measure(e.bounds.size.width, e.bounds.size.height)}
    >
      {surface.layer(6)}
      <Icon
        name={props.playing ? 'playFill' : 'pauseFill'}
        size={14}
        color={props.look.lcdAccent}
      />
      <Text
        style={{...face(30), ...shadowRoom(6), marginLeft: 0, marginRight: 6}}
      >
        {clock(props.position)}
      </Text>
      <View style={{flex: 1, justifyContent: 'center'}}>
        <Marquee
          text={props.title}
          offset={still() ? null : offset()}
          style={face(18)}
        />
        <Text
          style={{
            ...face(14),
            ...shadowRoom(6),
            color: props.look.lcdDim,
            numberOfLines: 1,
          }}
        >
          {`${props.channel}  ${clock(props.position)} / ${
            props.length > 0 ? clock(props.length) : '--:--'
          }`}
        </Text>
      </View>
      {props.look.spectrum && (
        <View
          accessible={false}
          style={{...METER, marginLeft: 12, pointerEvents: 'none'}}
        >
          <Drawn
            src={picture('meter')}
            left={0}
            top={0}
            width={METER.width}
            height={METER.height}
          />
          {Array.from({length: BARS}, (_, i) => (
            <View
              style={{
                position: 'absolute',
                left: i * step,
                bottom: 0,
                width: step,
                height: (Math.round(levels()[i] * ROWS) * METER.height) / ROWS,
                overflow: 'hidden',
              }}
            >
              <Image
                src={picture('column') ?? ''}
                accessible={false}
                style={{
                  position: 'absolute',
                  left: 0,
                  bottom: 0,
                  width: step,
                  height: METER.height,
                }}
              />
            </View>
          ))}
        </View>
      )}
    </View>
  );
}

/** The picture with what the skin puts round and under it (watch_page.dart
 * `_video`): a frame, a display or a deck. The picture stays where it is in
 * the tree whatever the skin, so its player is never made anew. With [on]
 * off (full screen, the mini player), only the picture. [width] is a framed
 * page's picture's, [fill] that the picture takes all the room. */
export function SkinUnderPicture(
  props: PlayingNow & {
    on: boolean;
    fill: boolean;
    width?: number;
    children: JSX.Element;
  },
) {
  const look = () => (props.on ? skinPlayer() : null);
  const framed = () => look()?.framed ?? false;
  const surface = skinSurface(() => (framed() ? 'playerFrame' : ''));
  const extras = () => {
    const l = look();
    return l !== null && (l.framed || l.style !== 'default');
  };
  const style = (): ViewStyle => {
    if (!extras()) return props.fill ? {flex: 1} : {};
    const padding = framed() ? FRAME_PADDING : 0;
    return {
      ...(props.width
        ? {width: props.width + padding * 2, alignSelf: 'center'}
        : {}),
      ...(framed()
        ? {
            padding,
            borderRadius: (parseFloat(String(token('radius-lg'))) || 0) + 6,
          }
        : {}),
      ...surface.style(),
    };
  };
  // The dark of lights off lies beside the picture and its frame, which
  // are drawn after it and so stay lit (`lightsOffHole`).
  return (
    <View style={props.fill ? {flex: 1} : undefined}>
      <If when={props.on}>
        <Dark />
      </If>
      <View
        style={style()}
        onLayout={e =>
          surface.measure(e.bounds.size.width, e.bounds.size.height)
        }
      >
        {framed() && surface.layer()}
        {props.children}
        {look()?.style === 'lcd' && <Lcd {...props} look={look()!} />}
        {look()?.style === 'deck' && <Deck {...props} look={look()!} />}
      </View>
    </View>
  );
}
