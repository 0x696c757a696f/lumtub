// The press of a `press: ripple` skin: Flutter's `InkRipple`, a circle that
// spreads from where the control was pressed, clipped to its shape. Every
// other skin, and reduced motion, keeps the flat wash of the control's own
// classes.
import {createAnimatedValue, Easing, signal, split, token, View} from 'nsh';
import {Button as BaseButton, type ButtonProps} from 'nsh/base';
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

/** The platform's button, drawing the skin's ripple in place of the flat
 * press where it has one. */
export function RippleButton(props: ButtonProps) {
  return (
    <If when={rippling()} else={<BaseButton {...props} />}>
      <Rippled {...props} />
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

// A view rather than the button, whose press does not say where it was.
function Rippled(props: ButtonProps) {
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
  // The flat wash gives way to the ripple; `selected:` is said by the state.
  const classes = () =>
    String(props.class ?? '')
      .replace('active:bg-ink-pressed', '')
      .replace('active:bg-foreground/33', 'active:bg-foreground/18')
      .replace(/selected:(\S+)/g, (_, c: string) => (props.selected ? c : ''));
  const ease = Easing.bezier(0.25, 0.1, 0.25, 1);

  function down(position: {x: number; y: number}) {
    at.set(position);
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
      onPress={() => props.onPress?.()}
      onPressDown={e => {
        down(e.position);
        props.onPressDown?.();
      }}
      onPressUp={() => {
        up();
        props.onPressUp?.();
      }}
      onLayout={e => {
        box.set(e.bounds.size);
        props.onLayout?.(e);
      }}
    >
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
      {props.children}
    </View>
  );
}
