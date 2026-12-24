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
import {Button as BaseButton, type ButtonProps} from 'nsh/base';
import {tv, tvStop} from '../app/tv';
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

type RippleButtonProps = ButtonProps & Pick<ViewProps, 'onFocus' | 'onBlur'>;

/** The platform's button, drawing the skin's ripple in place of the flat
 * press where it has one. On a TV it is a stop of the remote, unless its
 * caller made one of it ([onFocus]) to draw the focus. */
export function RippleButton(props: RippleButtonProps) {
  const [heard, rest] = split(props, ['onFocus', 'onBlur']);
  const stop =
    tv() && !heard.onFocus
      ? tvStop({off: () => props.disabled}).props
      : undefined;
  // The platform's button says only that the focus came into it.
  return (
    <If
      when={rippling()}
      else={
        <BaseButton
          {...rest}
          {...(stop ? {ref: stop.ref} : undefined)}
          onFocusIn={stop?.onFocus ?? heard.onFocus}
          onFocusOut={stop?.onBlur ?? heard.onBlur}
        />
      }
    >
      <Rippled {...props} {...stop} />
    </If>
  );
}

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

// A view rather than the button, whose press does not say where it was.
function Rippled(props: RippleButtonProps) {
  const [, rest] = split(props, [
    'class',
    'style',
    'selected',
    'selectedStyle',
    'busy',
    'expanded',
    'hasPopup',
    'role',
    'accessibilityLabel',
    'accessibilityHint',
    'accessibilityState',
    'onPress',
    'onPressDown',
    'onPressUp',
    'onLayout',
    'children',
  ]);
  const ripple = createRipple();
  // `selected:` is said by the state, not by the view.
  const classes = () =>
    ripple
      .classes(String(props.class ?? ''))
      .replace(/selected:(\S+)/g, (_, c: string) => (props.selected ? c : ''));

  return (
    <View
      // The rest goes to the view as it came: the TV remote's `ref`, focus
      // handlers, names and hit slop.
      {...rest}
      class={classes()}
      style={[props.style, props.selected ? props.selectedStyle : undefined]}
      role={props.role ?? 'button'}
      accessibilityLabel={props.accessibilityLabel ?? undefined}
      accessibilityHint={props.accessibilityHint ?? undefined}
      accessibilityState={{
        ...props.accessibilityState,
        selected: props.selected ?? props.accessibilityState?.selected,
        busy: props.busy ?? props.accessibilityState?.busy,
        expanded: props.expanded ?? props.accessibilityState?.expanded,
      }}
      onPress={() => {
        ripple.tap();
        props.onPress?.();
      }}
      onPressDown={e => {
        ripple.down(e);
        props.onPressDown?.();
      }}
      onPressUp={() => {
        ripple.up();
        props.onPressUp?.();
      }}
      onLayout={e => {
        ripple.measure(e);
        props.onLayout?.(e);
      }}
    >
      {ripple.layer(classes)}
      {props.children}
    </View>
  );
}
