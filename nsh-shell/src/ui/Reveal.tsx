import {createMotion, type JSX, LayoutAnimation, View} from 'nsh';
import {motionReduced} from './tokens';
import {REVEAL} from '../app/motion';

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

/** Animates the sizes and places the next change of what is shown moves
 * (`AnimatedSize`), over [duration] on [curve]; call it right before the
 * change. Nothing while animations are reduced. */
export function expanding(
  duration: number,
  curve: [number, number, number, number],
) {
  if (motionReduced()) return;
  LayoutAnimation.configureNext({
    duration,
    create: {type: 'easeOut', property: 'opacity'},
    update: {type: 'bezier', bezier: curve},
  });
}
