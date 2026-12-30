import {
  createMotion,
  type JSX,
  LayoutAnimation,
  View,
  type ViewStyle,
} from 'nsh';
import {motionReduced} from './tokens';
import {REVEAL} from '../app/motion';

const GROW_MS = 400;

/** Content taking a spinner's or a placeholder's place (`Reveal`): it fades
 * in while settling from a hair smaller, once, when first made. There at
 * once while animations are reduced. [fill] takes the room a list has and
 * only fades (`SliverReveal`). */
export function Reveal(props: {
  gap?: number;
  fill?: boolean;
  children?: JSX.Element;
}) {
  const m = createMotion(
    motionReduced()
      ? {}
      : {
          enter: {
            duration: REVEAL.duration,
            easing: REVEAL.easing,
            keyframes: props.fill
              ? {opacity: [0, 1]}
              : {opacity: [0, 1], scale: [REVEAL.scale, 1]},
          },
        },
  );
  return (
    <View
      style={{
        flex: props.fill ? 1 : undefined,
        gap: props.gap,
        opacity: m.opacity,
        transform: m.transform,
      }}
    >
      {props.children}
    </View>
  );
}

/** A bar that grows to its size when first made: up from its foot, or with
 * [across] from its start. There at once while animations are reduced. */
export function Grow(props: {
  across?: boolean;
  class?: string;
  style?: ViewStyle;
}) {
  const m = createMotion(
    motionReduced()
      ? {}
      : {
          enter: {
            duration: GROW_MS,
            easing: REVEAL.easing,
            keyframes: props.across ? {scaleX: [0, 1]} : {scaleY: [0, 1]},
          },
        },
  );
  return (
    <View
      class={props.class}
      style={{
        ...props.style,
        transformOrigin: props.across ? 'left' : 'bottom',
        transform: m.transform,
      }}
    />
  );
}

/** Animates the sizes and places the next change of what is shown moves
 * (`AnimatedSize`), over [duration] on [curve]; call it right before the
 * change. Nothing while animations are reduced. With [leaving], what goes
 * fades out too. */
export function expanding(
  duration: number,
  curve: [number, number, number, number],
  leaving?: boolean,
) {
  if (motionReduced()) return;
  LayoutAnimation.configureNext({
    duration,
    create: {type: 'easeOut', property: 'opacity'},
    delete: leaving ? {type: 'easeIn', property: 'opacity'} : undefined,
    update: {type: 'bezier', bezier: curve},
  });
}
