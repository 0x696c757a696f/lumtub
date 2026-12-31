// The press of a `press: ripple` skin: Flutter's `InkRipple`, a circle that
// spreads from where the control was pressed, clipped to its shape. Every
// other skin, and reduced motion, keeps the flat wash of the control's own
// classes.
import {
  createAnimatedValue,
  Easing,
  signal,
  split,
  token,
  View,
  type ViewProps,
} from 'nsh';
import type {ButtonProps} from 'nsh/base';
import {tv, tvStop} from '../app/tv';
import {lazyTip} from './Tip';
import {motionReduced} from './tokens';

/** `InkRipple`'s times, in milliseconds. */
const RIPPLE = {
  unconfirmed: 1000,
  fadeIn: 75,
  radius: 225,
  hold: 225,
  fadeOut: 150,
} as const;

type Box = {width: number; height: number};

/** The circle of a ripple in a [box]: as Flutter, half the diagonal across,
 * growing from 30% of that to 5 points past it. */
export function rippleCircle(box: Box): {diameter: number; from: number} {
  const target = Math.hypot(box.width, box.height) / 2;
  const diameter = 2 * (target + 5);
  return {diameter, from: (0.6 * target) / diameter};
}

/** Whether controls ripple: the skin asks for it and motion is not
 * reduced. */
export function rippling(): boolean {
  return Number(token('press-ripple')) === 1 && !motionReduced();
}

/** What a press target takes. */
export type PressTargetProps = Omit<
  ButtonProps,
  'tooltip' | 'accessibilityLabel' | 'accessibilityHint'
> &
  Pick<
    ViewProps,
    | 'onFocus'
    | 'onBlur'
    | 'onLongPress'
    | 'accessibilityLabel'
    | 'accessibilityHint'
  > & {
    /** Named in a bubble while the pointer rests on it. */
    tip?: string;
  };

/** The corner classes of [classes], so the ripple is cut as the control is. */
function corners(classes: string): string {
  return classes
    .split(' ')
    .filter(c => c.startsWith('rounded'))
    .join(' ');
}

/** The ripple of one control: its press handlers and the layer it draws.
 * [tap] is for a press that reported no press down (a key on some
 * platforms): a whole ripple from the centre, as Flutter's. */
export function createRipple() {
  const box = signal<Box>({width: 0, height: 0});
  const at = signal({x: 0, y: 0});
  const grow = createAnimatedValue(0);
  const fadeIn = createAnimatedValue(0);
  const fadeOut = createAnimatedValue(0);
  const circle = () => rippleCircle(box());
  const scale = () =>
    grow.interpolate({inputRange: [0, 1], outputRange: [circle().from, 1]});
  const travel = (from: number, to: number) =>
    grow.interpolate({
      inputRange: [0, 1],
      outputRange: [from, to].map(c => c - circle().diameter / 2),
    });
  const ease = Easing.bezier(0.25, 0.1, 0.25, 1);
  let downed = false;

  /** A key's press has no position: the ripple starts at the centre. */
  function down(e?: {position?: {x: number; y: number}}) {
    downed = true;
    at.set(e?.position ?? {x: box().width / 2, y: box().height / 2});
    grow.set(0);
    fadeIn.set(0);
    fadeOut.set(1);
    void fadeIn.timing(1, {duration: RIPPLE.fadeIn, easing: Easing.linear});
    void grow.timing(1, {duration: RIPPLE.unconfirmed, easing: ease});
  }
  function up() {
    void grow.timing(1, {duration: RIPPLE.radius, easing: ease});
    void fadeOut.timing(0, {
      delay: RIPPLE.hold,
      duration: RIPPLE.fadeOut,
      easing: Easing.linear,
    });
  }

  return {
    down,
    up,
    tap() {
      if (!downed) {
        down();
        up();
      }
      downed = false;
    },
    measure(e: {bounds: {size: Box}}) {
      box.set(e.bounds.size);
    },
    /** The control's [classes] without their flat wash while it ripples. */
    classes(classes: string): string {
      if (!rippling()) return classes;
      return classes
        .replace('active:bg-ink-pressed', '')
        .replace(
          /active:bg-(chip-selected|chip|foreground)\/(33|70)/,
          (_, c: string) => (c === 'foreground' ? `active:bg-${c}/18` : ''),
        );
    },
    /** The circle, cut to the corners of the control's [classes]; the
     * control's first child. */
    layer(classes: () => string) {
      return (
        <If when={rippling()}>
          <View
            accessible={false}
            class={`absolute inset-0 overflow-hidden ${corners(classes())}`}
            style={{pointerEvents: 'none', opacity: fadeOut}}
          >
            <View
              style={{
                position: 'absolute',
                left: 0,
                top: 0,
                width: circle().diameter,
                height: circle().diameter,
                borderRadius: circle().diameter / 2,
                backgroundColor: token('ink-pressed'),
                opacity: fadeIn,
                transform: [
                  {translateX: travel(at().x, box().width / 2)},
                  {translateY: travel(at().y, box().height / 2)},
                  {scale: scale()},
                ],
              }}
            />
          </View>
        </If>
      );
    },
  };
}

/** The app's press target, drawing the skin's ripple in place of the flat
 * press where it has one. On a TV it is a stop of the remote, unless its
 * caller made one of it ([onFocus]) to draw the focus. A view rather than
 * the platform's button, which says neither where it was pressed nor which
 * view has the focus, and takes three times as long to make. */
export function RippleButton(props: PressTargetProps) {
  const [, rest] = split(props, [
    'class',
    'selected',
    'selectedStyle',
    'busy',
    'expanded',
    'hasPopup',
    'role',
    'accessibilityState',
    'onFocus',
    'onBlur',
    'onFocusIn',
    'onFocusOut',
    'onMouseEnter',
    'onMouseLeave',
    'onPress',
    'onPressDown',
    'onPressUp',
    'onLayout',
    'hitSlop',
    'style',
    'tip',
    'children',
  ]);
  const stop =
    tv() && !props.onFocus
      ? tvStop({off: () => props.disabled}).props
      : undefined;
  // Made with the skin's first ripple: most skins have none.
  let made: ReturnType<typeof createRipple> | undefined;
  const ripple = () => (rippling() ? (made ??= createRipple()) : undefined);
  const bubble = lazyTip(() => props.tip);
  // `selected:` is said by the state, not by the view.
  const classes = () => {
    const all = String(props.class ?? '');
    return (ripple()?.classes(all) ?? all).replace(
      /selected:(\S+)/g,
      (_, c: string) => (props.selected ? c : ''),
    );
  };

  return (
    <View
      // The rest goes to the view as it came: the TV remote's `ref`, focus
      // handlers, names and hit slop.
      {...rest}
      {...(stop ? {ref: stop.ref} : undefined)}
      // One that takes no press leaves the room round it to its neighbours.
      hitSlop={props.disabled ? undefined : props.hitSlop}
      class={classes()}
      style={[props.style, props.selected ? props.selectedStyle : undefined]}
      role={props.role ?? 'button'}
      accessibilityState={{
        ...props.accessibilityState,
        selected: props.selected ?? props.accessibilityState?.selected,
        busy: props.busy ?? props.accessibilityState?.busy,
        expanded: props.expanded ?? props.accessibilityState?.expanded,
      }}
      tooltip={bubble.bubble()}
      onFocus={stop?.onFocus ?? props.onFocus}
      onBlur={stop?.onBlur ?? props.onBlur}
      onFocusIn={() => {
        bubble.focus();
        props.onFocusIn?.();
      }}
      onFocusOut={() => {
        bubble.leave();
        props.onFocusOut?.();
      }}
      onMouseEnter={e => {
        bubble.enter();
        props.onMouseEnter?.(e);
      }}
      onMouseLeave={e => {
        bubble.leave();
        props.onMouseLeave?.(e);
      }}
      onPress={() => {
        ripple()?.tap();
        props.onPress?.();
      }}
      onPressDown={e => {
        bubble.leave();
        ripple()?.down(e);
        props.onPressDown?.();
      }}
      onPressUp={() => {
        ripple()?.up();
        props.onPressUp?.();
      }}
      onLayout={e => {
        ripple()?.measure(e);
        props.onLayout?.(e);
      }}
    >
      {ripple()?.layer(classes)}
      {props.children}
    </View>
  );
}
