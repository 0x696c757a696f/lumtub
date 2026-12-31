import {
  fontScale,
  type JSX,
  signal,
  Text,
  token,
  View,
  type ViewRef,
} from 'nsh';
import {
  Button as M3Button,
  IconButton as M3IconButton,
  type ButtonVariant as M3Variant,
} from 'nsh-m3';
import {FillIcon} from './FillIcon';
import {Icon, type IconProps, type IconTone} from './Icon';
import {Spinner} from './Spinner';
import {M3_RING, m3Look} from './m3';
import {skinHasState, skinSurface} from './Surface';
import type {IconName} from './icons';
import {type ColorRole, tint} from './colors';
import {
  chipIcon,
  control,
  DENSE_CHIP,
  fingerMargin,
  fingers,
  fingerSize,
  BUTTON_LAYER,
  pressMotion,
  pressTarget,
  slopFor,
  space,
  type,
  tvCorner,
} from './tokens';
import {RippleButton} from './Ripple';
import {tv, tvStop, TV} from '../app/tv';

/** How a button looks: `primary` for the one main action of a view,
 * `secondary` for the others, `quiet` those of the learning pages, on a
 * faint wash (`LearningStyle.soft`), `even` those in a row where none is the
 * main one: outlined, or the skin's main button (`_besideButton`),
 * `outline` one the skin never draws, `tonal` a filled button in the chosen
 * colour (`IconButton.filledTonal`), `ghost` inside toolbars and rows, `bar`
 * a ghost on the top bar in the skin's colour for it, `video`
 * over a playing video (white, named by a tooltip), `disc` that one on a
 * dark round ground of its own, for a small window, `chip` and `chosen` a
 * choice chip and the one picked, `picked` that one filled in the text's
 * colour, as the learning pages do, `soft` a faint wash over a video and
 * `stop` what ends a recording (red); `sceneMain` (the learning green) and
 * `scene` are the main action and the others on a review's scene, drawn as
 * the skin's own buttons on its dark side (`sceneTheme`). */
export type ButtonVariant =
  | 'primary'
  | 'secondary'
  | 'quiet'
  | 'even'
  | 'outline'
  | 'tonal'
  | 'ghost'
  | 'bar'
  | 'video'
  | 'disc'
  | 'chip'
  | 'chosen'
  | 'picked'
  | 'soft'
  | 'stop'
  // The sponsors' pink with white words, the same under every skin.
  | 'sponsor'
  | 'sceneMain'
  | 'scene';

/** How large a button is; `inline` sits under the text it acts on, drawn
 * small with no margin, its press target still a finger's (Flutter's
 * compact, shrink-wrapped `TextButton`). */
export type ButtonSize = 'sm' | 'md' | 'inline';

/** The least width of a button with words (Material's `minimumSize`). */
const MIN_WIDTH = 64;

/** The height of a line of its words, in points. */
const WORDS_LINE = 17;

/** The drawn height of an `inline` button. */
const INLINE_HEIGHT = 32;

export interface ButtonProps {
  /** The words on it; for an icon-only button, its accessibility label. */
  label: string;
  /** What a screen reader says, when the words alone do not tell which
   * one it is ("Reset: Mute"); it starts with [label]. */
  accessibilityLabel?: string;
  /** Its tooltip, where the words leave something to say. */
  hint?: string;
  icon?: IconName;
  /** The icon stands after the words, as a caret that leads on. */
  iconAfter?: boolean;
  /** Shows the icon alone (`label` is still read out). */
  iconOnly?: boolean;
  variant?: ButtonVariant;
  size?: ButtonSize;
  disabled?: boolean;
  busy?: boolean;
  /** Not usable yet, as while its video is fetched: a press does nothing and
   * a screen reader says it is unavailable, but it is drawn at full
   * strength, as the Flutter app's player controls are. */
  waiting?: boolean;
  /** Draws the icon filled (a selected state, a player control). */
  fill?: boolean;
  /** [fill] says it is chosen: the icon fills in with a pop (a favourite's
   * heart), rather than swapping. */
  fills?: boolean;
  /** Marks it on, as a toggle (theater mode); an outlined one is drawn in
   * the chosen colour. */
  active?: boolean;
  /** Its size in points, over the size's own (player controls). */
  width?: number;
  /** Drawn exactly this tall (and [width] wide, where given), with no
   * finger's margin (the player's bars, a row of filters); the press target
   * still grows. */
  height?: number;
  /** What its page is there for: a TV's page opens with the remote on the
   * first of these, as on its first video. */
  content?: boolean;
  /** What it stands for on a TV: what is drawn in its place under the same
   * name takes over the remote (another video's Play). */
  place?: string;
  /** Gives the caller its focus on a TV. */
  focus?: (focus: () => void) => void;
  iconSize?: number;
  /** The room at its sides, over its look's own. */
  pad?: number;
  /** Its colour, where it says more than the words (a favourite's heart). */
  iconTone?: IconTone;
  /** Draws what stands in the place of an icon, at the icon's size. */
  glyph?: (size: number) => JSX.Element;
  /** The mark that travels between the chips of a strip (`createGlide`):
   * once it is drawn the chosen chip leaves its ground to it. */
  mark?: {
    place: (view: ViewRef) => void;
    laid: () => void;
    drawn: () => boolean;
  };
  /** What stands after the words, given the role they are drawn in: the
   * key that presses it, how long a choice lasts. */
  end?: (tone: IconTone) => JSX.Element;
  /** A row as wide as its place, its words at the start. */
  wide?: boolean;
  /** The colour of what it means (a grade): a faint ground and a line of
   * it, where the skin draws no button of its own. */
  hue?: ColorRole;
  /** A `ghost` in the quiet colour (Show all under a fold). */
  muted?: boolean;
  /** What a long press or a right click does. */
  onHold?: () => void;
  onPress?: () => void;
}

/** The filled button of a skin that draws none: the text colour filled, the
 * page's colour over it at 14% on hover and twice 26% pressed
 * (`FilledButtonTheme`). */
const INVERSE =
  'bg-foreground hover:bg-foreground/86 active:bg-foreground/55 disabled:bg-foreground/12';

const LEARN = 'bg-learn hover:bg-learn-hover active:bg-learn-active';
const SOFT = 'bg-on-video/10 hover:bg-on-video/20 active:bg-on-video/25';

const OUTLINED = `bg-transparent border border-border ${BUTTON_LAYER}`;

const surface: Record<ButtonVariant, string> = {
  primary: `bg-primary ${BUTTON_LAYER}`,
  secondary: OUTLINED,
  even: OUTLINED,
  outline: OUTLINED,
  quiet: `bg-foreground/8 ${BUTTON_LAYER}`,
  tonal: `bg-selected ${BUTTON_LAYER}`,
  ghost: `bg-transparent ${BUTTON_LAYER}`,
  bar: `bg-transparent ${BUTTON_LAYER}`,
  video: 'bg-transparent hover:bg-on-video/8 active:bg-on-video/33',
  disc: 'bg-video/70 hover:bg-video/85 active:bg-video',
  chip: 'bg-chip hover:bg-chip/92 active:bg-chip/70 border border-chip-border',
  chosen:
    'bg-chip-selected hover:bg-chip-selected/92 active:bg-chip-selected/70 border border-chip-selected-border',
  picked: `${INVERSE} border border-foreground`,
  soft: SOFT,
  stop: 'bg-stop hover:bg-stop-hover active:bg-stop-active',
  sponsor: 'bg-[#ea4aaa] hover:bg-[#ea4aaa]/92 active:bg-[#ea4aaa]/80',
  sceneMain: LEARN,
  scene: SOFT,
};

/** A button in the colour of what it means: the strength of its ground, of
 * that ground hovered or pressed, and of its line, and the line's width. */
const HUE = {ground: 0.08, near: 0.16, line: 0.6, width: 1.5};

/** The words on it. */
const INVERSE_INK: {text: string; icon: IconTone} = {
  text: 'text-background',
  icon: 'background',
};

const LEARN_INK: {text: string; icon: IconTone} = {
  text: 'text-learn-foreground',
  icon: 'learn-foreground',
};
const VIDEO_INK: {text: string; icon: IconTone} = {
  text: 'text-on-video',
  icon: 'on-video',
};

const PLAIN_INK: {text: string; icon: IconTone} = {
  text: 'text-foreground',
  icon: 'foreground',
};
const ACTIVE_INK: {text: string; icon: IconTone} = {
  text: 'text-primary',
  icon: 'primary',
};
const MUTED_INK: {text: string; icon: IconTone} = {
  text: 'text-muted-foreground',
  icon: 'muted-foreground',
};

const ink: Record<ButtonVariant, {text: string; icon: IconTone}> = {
  primary: {text: 'text-primary-foreground', icon: 'primary-foreground'},
  secondary: {text: 'text-secondary-foreground', icon: 'foreground'},
  quiet: PLAIN_INK,
  even: PLAIN_INK,
  outline: PLAIN_INK,
  tonal: {text: 'text-selected-foreground', icon: 'selected-foreground'},
  ghost: PLAIN_INK,
  bar: {text: 'text-topbar-foreground', icon: 'topbar-foreground'},
  video: VIDEO_INK,
  disc: VIDEO_INK,
  chip: {text: 'text-chip-foreground', icon: 'chip-foreground'},
  chosen: {
    text: 'text-chip-selected-foreground',
    icon: 'chip-selected-foreground',
  },
  picked: INVERSE_INK,
  soft: VIDEO_INK,
  stop: VIDEO_INK,
  sponsor: VIDEO_INK,
  sceneMain: LEARN_INK,
  scene: VIDEO_INK,
};

/** The skin's surface each variant is drawn as (`controls.button`,
 * `primaryButton`), over the theme's colours. */
const SKIN_PART: Partial<Record<ButtonVariant, string>> = {
  primary: 'primaryButton',
  secondary: 'button',
  quiet: 'button',
  even: 'primaryButton',
  sceneMain: 'primaryButton',
  scene: 'button',
};
/** The variants on a review's scene, and those on dark glass or a video. */
const SCENE = new Set<ButtonVariant>(['sceneMain', 'scene']);
const DARK = new Set<ButtonVariant>([
  ...SCENE,
  'video',
  'disc',
  'soft',
  'stop',
  'sponsor',
]);

/** The variants whose words keep their own colour where the skin draws no
 * button. */
const OWN_INK = new Set<ButtonVariant>([...SCENE, 'quiet', 'even']);

/** The chosen chip's ground where a travelling mark is drawn under it. */
const MARKED = `bg-transparent border border-transparent ${BUTTON_LAYER}`;

const SKIN_BUTTON_INK: {text: string; icon: IconTone} = {
  text: 'text-button-foreground',
  icon: 'button-foreground',
};
const SKIN_MAIN_INK: {text: string; icon: IconTone} = {
  text: 'text-primary-button-foreground',
  icon: 'primary-button-foreground',
};
/** The words' colour on each skin surface a button is drawn as. */
const SKIN_INK: Partial<Record<ButtonVariant, {text: string; icon: IconTone}>> =
  {
    secondary: SKIN_BUTTON_INK,
    quiet: SKIN_BUTTON_INK,
    primary: SKIN_MAIN_INK,
    even: SKIN_MAIN_INK,
    scene: {
      text: 'text-scene-button-foreground',
      icon: 'scene-button-foreground',
    },
    sceneMain: {
      text: 'text-scene-primary-button-foreground',
      icon: 'scene-primary-button-foreground',
    },
  };

/** A TV's worded button under the remote: the text colour filled, dimmed
 * while OK is held, its words black or white on it (docs/TV.md section 2,
 * `tvControls`). */
const TV_LIT = 'bg-tv-focus active:bg-tv-focus-pressed';
const TV_LIT_INK: {text: string; icon: IconTone} = {
  text: 'text-tv-focus-foreground',
  icon: 'tv-focus-foreground',
};
/** The same on dark glass or a video, under every theme. */
const TV_LIT_DARK = 'bg-on-video active:bg-on-video/72';
const TV_LIT_DARK_INK: {text: string; icon: IconTone} = {
  text: 'text-video',
  icon: 'video',
};
/** A TV's grounds while the remote is elsewhere. A full fill means the
 * focus there, so the filled button rests as a tint, a chip that is on
 * takes the accent's tint and line, and words alone get a faint ground. */
const TV_REST = {
  filled: 'bg-foreground/14',
  chosen: 'bg-tv-chosen border-2 border-primary',
  ghost: 'bg-foreground/10',
} as const;
/** An icon alone under the remote: a wash and a ring, as many icons have
 * a colour of their own that a fill would hide. */
const TV_ICON_LIT = 'focus:bg-foreground/20 focus:active:bg-foreground/34';

/** An nsh-m3 button's variant and the colour its icon is drawn in. */
interface M3Kind {
  variant: M3Variant;
  tone: IconTone;
}

/** The Legacy look's button for each variant of the app's (nsh-m3's), and
 * the colour its icon is drawn in; the kinds over a video or the learning
 * pack's glass stay the app's own. */
const M3_KINDS: Partial<Record<ButtonVariant, M3Kind>> = {
  primary: {variant: 'filled', tone: 'primary-foreground'},
  secondary: {variant: 'outlined', tone: 'primary'},
  even: {variant: 'outlined', tone: 'primary'},
  outline: {variant: 'outlined', tone: 'primary'},
  ghost: {variant: 'text', tone: 'muted-foreground'},
  bar: {variant: 'text', tone: 'topbar-foreground'},
};

/** The app's button: nsh-m3's in the Legacy look, else the platform's
 * button (focus, keys, screen readers) drawn in the skin's colours. */
export function Button(props: ButtonProps) {
  const kind = () =>
    m3Look() &&
    !tv() &&
    !props.width &&
    !props.waiting &&
    !props.hue &&
    props.size !== 'inline'
      ? M3_KINDS[props.variant ?? 'secondary']
      : undefined;
  return (
    <If when={kind()} else={<SkinButton {...props} />}>
      {k => <M3Content {...props} kind={k()} />}
    </If>
  );
}

/** A button's icon; one that [fills] pops as it is chosen. */
function Glyph(props: IconProps & {fills?: boolean}) {
  return props.fills ? (
    <FillIcon {...props} selected={props.fill} />
  ) : (
    <Icon {...props} />
  );
}

/** [props] as an nsh-m3 button of [kind]. */
function M3Content(props: ButtonProps & {kind: M3Kind}) {
  // A finger's button is 48 points (Flutter's IconButton).
  const look = () => `${M3_RING} ${fingerSize()}`;
  const size = () => props.iconSize ?? (bigIcon(props) ? 24 : 18);
  const marked = () => !!(props.icon || props.glyph);
  const icon = () => (
    <If
      when={props.glyph}
      else={
        <If when={props.icon}>
          {name => (
            <Glyph
              name={name() as IconName}
              size={size()}
              fill={props.fill}
              fills={props.fills}
              tone={props.iconTone ?? props.kind.tone}
            />
          )}
        </If>
      }
    >
      {props.glyph?.(size())}
    </If>
  );
  return (
    <If
      when={props.iconOnly}
      else={
        <M3Button
          label={props.label}
          accessibilityLabel={props.accessibilityLabel ?? props.label}
          variant={props.kind.variant}
          class={look()}
          size={props.size === 'sm' ? 'extraSmall' : 'small'}
          disabled={props.disabled}
          loading={props.busy}
          leadingIcon={marked() && !props.iconAfter ? icon() : undefined}
          trailingIcon={
            marked() && props.iconAfter ? icon() : props.end?.(props.kind.tone)
          }
          onPress={props.onPress}
        />
      }
    >
      <M3IconButton
        accessibilityLabel={props.accessibilityLabel ?? props.label}
        variant={props.kind.variant}
        class={look()}
        size={props.size === 'sm' ? 'extraSmall' : 'small'}
        selected={props.active}
        disabled={props.disabled}
        loading={props.busy}
        onPress={props.onPress}
      >
        {icon()}
      </M3IconButton>
    </If>
  );
}

/** An icon alone is 24 points, as Flutter's `IconButton`; a small one keeps
 * its size under a pointer. */
function bigIcon(props: ButtonProps): boolean {
  return !!props.iconOnly && (props.size !== 'sm' || fingers());
}

function SkinButton(props: ButtonProps) {
  const variant = () => props.variant ?? 'secondary';
  const hovered = signal(false);
  const pressed = signal(false);
  /** The skin's surface for the raised kinds, with its shadows and glow
   * (`SurfaceDecoration`). */
  const part = () => SKIN_PART[variant()] ?? '';
  const scene = () => SCENE.has(variant());
  const look = skinSurface(() => {
    if (!part()) return '';
    if (pressed()) return `${part()}:pressed`;
    return hovered() ? `${part()}:hover` : part();
  }, scene);
  const lacks = (state: 'hover' | 'pressed') =>
    !part() || !skinHasState(part(), state, scene() || undefined);
  const off = () => !!props.disabled && !props.waiting;
  const inverse = () => variant() === 'primary' && !look.has();
  // On a TV a stop of the remote, as tall as one (docs/TV.md section 2).
  const stop = tv()
    ? tvStop({
        content: props.content,
        key: props.place,
        off: () => props.disabled || props.waiting,
      })
    : null;
  if (stop) props.focus?.(stop.focus);
  const place = (view: ViewRef) => {
    stop?.props.ref(view);
    props.mark?.place(view);
  };
  /** A TV's worded button, which has the four states of its own. */
  const tvWorded = () => !!stop && !props.iconOnly;
  const lit = () => tvWorded() && !!stop?.focused();
  const on = () => variant() === 'chosen' || variant() === 'picked';
  const chip = () => variant() === 'chip' || on();
  const outlinedOn = () => !!props.active && variant() === 'secondary';
  /** A chip with an icon before its words, spaced as Material's. */
  const iconChip = () =>
    chip() && !stop && !props.height && !!(props.icon ?? props.glyph);
  const words = () => {
    // A grade keeps its own colour under the remote (`hue` below).
    if (lit() && !props.hue)
      return DARK.has(variant()) ? TV_LIT_DARK_INK : TV_LIT_INK;
    if (tvWorded() && (inverse() || chip())) return ink.ghost;
    if (inverse()) return INVERSE_INK;
    if (props.muted) return MUTED_INK;
    if (outlinedOn()) return ACTIVE_INK;
    const own = OWN_INK.has(variant()) && !look.has();
    const skinned = own ? undefined : SKIN_INK[variant()];
    return skinned ?? ink[variant()];
  };
  const ground = () => {
    if (lit() && !props.hue) return DARK.has(variant()) ? TV_LIT_DARK : TV_LIT;
    if (tvWorded()) {
      if (on()) return TV_REST.chosen;
      if (inverse()) return TV_REST.filled;
      if (variant() === 'ghost') return TV_REST.ghost;
    }
    if (variant() === 'chosen' && props.mark?.drawn()) return MARKED;
    // The skin's fill is the whole ground: a colour under it would show at
    // its edges.
    if (hued()) return 'bg-transparent';
    if (look.has())
      return part() === 'primaryButton' && !look.filled()
        ? scene()
          ? 'bg-learn'
          : 'bg-primary'
        : 'bg-transparent';
    if (outlinedOn())
      return `bg-transparent border border-primary/60 ${BUTTON_LAYER}`;
    return inverse() ? INVERSE : surface[variant()];
  };
  /** What it means colours it, where the skin draws no button. */
  const hued = () => (look.has() && !lit() ? undefined : props.hue);
  const hueStyle = (hue: ColorRole) => {
    const near = lit() || hovered() || pressed();
    return {
      backgroundColor: tint(hue, near ? HUE.near : HUE.ground),
      borderWidth: lit() ? 2 : HUE.width,
      borderColor: tint(hue, near ? 1 : HUE.line),
    };
  };
  /** The skin's own surface steps aside for the focus fill, so the focus
   * looks the same under every skin. */
  const skinned = () => look.has() && !lit();
  const corner = () =>
    stop
      ? tvCorner()
      : variant() === 'disc'
        ? height() / 2
        : parseFloat(String(token('radius')));
  // An icon alone is a finger's square on a phone; words keep their drawn
  // height and get the room round it, and so does a filled icon (Material's
  // `IconButton.filled` and `.filledTonal`, 40 in a place of 48).
  const filled = () =>
    variant() === 'primary' ||
    variant() === 'secondary' ||
    variant() === 'tonal';
  const inline = () => props.size === 'inline' && !stop;
  const height = () => {
    if (stop) return TV.focusMin;
    if (props.size === 'inline') return INLINE_HEIGHT;
    if (props.height) return props.height;
    if (chip()) return props.size === 'sm' ? DENSE_CHIP : control.chip;
    const drawn = control[props.size ?? 'md'];
    if (!props.iconOnly || !fingers()) return drawn;
    return filled()
      ? Math.max(drawn, control.md)
      : Math.max(drawn, pressTarget);
  };
  /** Words too long for their room go on in a second line, as Material's do,
   * where the button is high enough for two. */
  const wraps = () =>
    !chip() &&
    !stop &&
    !inline() &&
    height() >= 2 * WORDS_LINE * fontScale() + 4;
  const width = () => {
    const worded = !props.iconOnly && !inline() && !props.width;
    const drawn = props.width ?? (worded && !chip() ? MIN_WIDTH : height());
    if (props.height || !fingers() || inline()) return drawn;
    if (props.iconOnly && filled()) return drawn;
    return Math.max(drawn, pressTarget);
  };
  const iconSize = () => {
    if (props.iconSize !== undefined) return props.iconSize;
    if (bigIcon(props)) return 24;
    if (props.size === 'inline') return 14;
    if (chip()) return 18;
    return props.size === 'sm' ? 16 : 18;
  };
  const padding = () => {
    if (props.iconOnly) return 0;
    if (props.pad !== undefined) return props.pad;
    if (stop) return chip() ? TV.chipPadding : TV.buttonPadding;
    if (inline()) return space.xs;
    return props.size === 'sm' || chip() || variant() === 'ghost'
      ? space.md
      : space.lg;
  };
  return (
    <RippleButton
      {...stop?.props}
      accessibilityLabel={props.accessibilityLabel ?? props.label}
      tip={props.hint ?? (props.iconOnly ? props.label : undefined)}
      accessibilityState={
        props.active === undefined ? undefined : {selected: props.active}
      }
      disabled={props.disabled || props.waiting}
      busy={props.busy}
      hitSlop={slopFor(height())}
      ref={place}
      onPress={props.onPress}
      onContextMenu={props.onHold}
      onLongPress={fingers() ? props.onHold : undefined}
      onLayout={e => {
        look.measure(e.bounds.size.width, e.bounds.size.height);
        props.mark?.laid();
      }}
      onMouseEnter={() => hovered.set(true)}
      onMouseLeave={() => hovered.set(false)}
      onPressDown={() => pressed.set(true)}
      onPressUp={() => pressed.set(false)}
      class={`group ${ground()} rounded-(--radius) ${pressMotion()} ${off() && !inverse() && !look.has() ? 'opacity-38' : ''} ${stop ? (props.iconOnly ? TV_ICON_LIT : '') : 'focus-visible:ring-2 focus-visible:ring-ring'}`}
      style={{
        height: height(),
        ...(stop || variant() === 'disc'
          ? {borderRadius: corner()}
          : undefined),
        ...(stop && props.iconOnly && stop.focused()
          ? {borderWidth: TV.focusBorder, borderColor: token('tv-focus')}
          : undefined),
        minWidth: width(),
        maxWidth: '100%',
        marginVertical: inline() || props.height ? 0 : fingerMargin(height()),
        paddingHorizontal: padding(),
        paddingStart: iconChip() ? chipIcon.start : undefined,
        flexDirection: props.iconAfter ? 'row-reverse' : 'row',
        alignItems: 'center',
        justifyContent: 'center',
        gap: iconChip() ? chipIcon.gap : space.sm,
        ...(skinned() ? look.style() : undefined),
        ...(hued() ? hueStyle(hued() as ColorRole) : undefined),
      }}
    >
      <If when={skinned()}>
        <View
          accessible={false}
          style={{
            position: 'absolute',
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
            opacity: off() ? 0.3 : 1,
            pointerEvents: 'none',
          }}
        >
          {look.layer(corner())}
        </View>
        {/* A skin with no look of its own for a state still answers, with
            a lighter or darker wash. */}
        <View
          accessible={false}
          class={`rounded-(--radius) ${lacks('hover') ? 'group-hover:bg-on-video/14' : ''} ${lacks('pressed') ? 'group-active:bg-video/16' : ''} ${pressMotion()}`}
          style={{
            ...(stop ? {borderRadius: corner()} : undefined),
            position: 'absolute',
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
            pointerEvents: 'none',
          }}
        />
      </If>
      <If when={props.busy}>
        <Spinner size={iconSize()} onPrimary={variant() === 'primary'} />
      </If>
      <If when={!props.busy && !props.glyph && props.icon}>
        {name => (
          <Glyph
            name={name() as IconName}
            size={iconSize()}
            fill={props.fill}
            fills={props.fills}
            tone={
              props.iconTone && !lit()
                ? props.iconTone
                : props.active && variant() === 'video'
                  ? 'inverse-primary'
                  : props.active && variant() === 'ghost'
                    ? 'primary'
                    : words().icon
            }
          />
        )}
      </If>
      <If when={!props.busy && props.glyph}>{props.glyph?.(iconSize())}</If>
      <If when={!props.iconOnly}>
        <Text
          testID={lit() ? 'tv-focus' : undefined}
          class={off() && inverse() ? 'text-foreground/38' : words().text}
          style={{
            flex: props.wide ? 1 : undefined,
            flexShrink: 1,
            opacity: off() && look.has() ? 0.6 : 1,
            fontSize: stop
              ? TV.buttonType
              : inline()
                ? type.caption
                : type.body,
            fontWeight: variant() === 'chip' ? '400' : '600',
            textAlign: wraps() ? 'center' : undefined,
            numberOfLines: wraps() ? 2 : 1,
          }}
        >
          {props.label}
        </Text>
        {props.end?.(words().icon)}
      </If>
    </RippleButton>
  );
}

/** A key that presses a button, as a small key cap in the [tone] of its
 * words (`_KeyCap`). */
export function KeyCap(props: {label: string; tone: IconTone}) {
  return (
    <View
      accessible={false}
      style={{
        paddingHorizontal: space.xs,
        paddingVertical: 1,
        borderRadius: 4,
        borderWidth: 1,
        borderColor: tint(props.tone, 0.5),
      }}
    >
      <Text
        style={{
          color: token(props.tone),
          fontSize: type.small,
          fontWeight: '600',
        }}
      >
        {props.label}
      </Text>
    </View>
  );
}

/** A row of buttons. */
export function ButtonRow(props: {children?: JSX.Element}) {
  return (
    <View style={{flexDirection: 'row', alignItems: 'center', gap: space.sm}}>
      {props.children}
    </View>
  );
}
