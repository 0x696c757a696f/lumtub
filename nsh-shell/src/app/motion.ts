// The Flutter app's curves and times for what moves (lib/ui/motion.dart and
// the transitions its libraries draw), in one place. The general durations
// are `motion` in `src/ui/tokens.ts`.

import {Easing, type Keyframe} from 'nsh';

/** `Ease.curve`: settles into place. */
export const EASE = Easing.bezier(0.22, 1, 0.36, 1);
/** `Curves.ease`, a tapped tab's way to its page. */
export const TAB_EASE = Easing.bezier(0.25, 0.1, 0.25, 1);
/** `Curves.easeOut`, the back swipe's way home. */
export const EASE_OUT = Easing.bezier(0, 0, 0.58, 1);
export const EASE_IN = Easing.bezier(0.42, 0, 1, 1);
export const FAST_OUT_SLOW_IN = Easing.bezier(0.4, 0, 0.2, 1);
export const LINEAR_TO_EASE_OUT = Easing.bezier(0.35, 0.91, 0.33, 0.97);

/** Milliseconds, beside `motion`. */
export const TIMES = {
  /** The only fade left while animations are reduced (`Motion.quiet`). */
  quiet: 150,
  /** A dialog coming in, under a finger and with a mouse. */
  dialogTouch: 340,
  dialog: 230,
  /** A dialog going (`dialogAnimation`'s reverse). */
  dialogClose: 150,
  /** A back swipe let go too early. */
  backSettle: 220,
  /** A swiped pushed page going the rest of the way
   * (`kDroppedSwipePageAnimationDuration`). */
  swipeAway: 350,
  /** A tapped tab (`kTabScrollDuration`). */
  tab: 300,
  /** Page transitions: Material's `FadeForwards`, `Zoom`, `FadeUpwards` and
   * Cupertino's. */
  fadeForwards: 450,
  zoom: 300,
  fadeUpwards: 300,
  cupertino: 500,
} as const;

/** The spring a swiped page settles with (`PageScrollPhysics`). */
export const PAGE_SPRING = {stiffness: 100, damping: 15.56, mass: 0.5};

/** A tapped dialog grows from this size in place (`DialogGrowth.inPlace`). */
export const DIALOG_FROM = 0.94;
/** A dialog from a press grows from this size (`DialogGrowth.fromPress`). */
export const DIALOG_FROM_PRESS = 0.8;
/** A page between the bottom bar's tabs slides in this part of its width
 * (`PageSwitcher.distance`). */
export const TAB_PAGE_SLIDE = 0.08;

/** A `ThreePointCubic` from [from] to [to] as keyframes: two cubics that
 * meet at ([midT], [midY]). */
function threePoint(
  from: number,
  to: number,
  [a1x, a1y, b1x, b1y]: number[],
  [midT, midY]: number[],
  [a2x, a2y, b2x, b2y]: number[],
): Keyframe[] {
  const first = (x: number, y: number) => [x / midT, y / midY];
  const second = (x: number, y: number) => [
    (x - midT) / (1 - midT),
    (y - midY) / (1 - midY),
  ];
  const [p, q] = [first(a1x, a1y), first(b1x, b1y)];
  const [r, s] = [second(a2x, a2y), second(b2x, b2y)];
  return [
    {offset: 0, value: from, easing: Easing.bezier(p[0], p[1], q[0], q[1])},
    {
      offset: midT,
      value: from + (to - from) * midY,
      easing: Easing.bezier(r[0], r[1], s[0], s[1]),
    },
    {offset: 1, value: to},
  ];
}

/** `Curves.easeInOutCubicEmphasized`. */
export const emphasized = (from: number, to: number) =>
  threePoint(
    from,
    to,
    [0.05, 0, 0.133333, 0.06],
    [0.166666, 0.4],
    [0.208333, 0.82, 0.25, 1],
  );

/** `Curves.fastEaseInToSlowEaseOut`. */
export const fastEaseInToSlowEaseOut = (from: number, to: number) =>
  threePoint(
    from,
    to,
    [0.056, 0.024, 0.108, 0.3085],
    [0.198, 0.541],
    [0.3655, 1, 0.5465, 0.989],
  );

/** `Curves.easeOutCubic` (`Ease.out`), as points for a layout animation and
 * as an easing. */
export const EASE_OUT_CUBIC_POINTS: [number, number, number, number] = [
  0.215, 0.61, 0.355, 1,
];
export const EASE_OUT_CUBIC = Easing.bezier(...EASE_OUT_CUBIC_POINTS);
/** `Curves.easeInCubic`. */
export const EASE_IN_CUBIC = Easing.bezier(0.55, 0.055, 0.675, 0.19);
export const EASE_POINTS: [number, number, number, number] = [0.22, 1, 0.36, 1];
/** `Curves.easeIn`, an `ExpansionTile`'s. */
export const EASE_IN_POINTS: [number, number, number, number] = [0.42, 0, 1, 1];
/** `Reveal`: how content comes in. */
export const REVEAL = {
  duration: 200,
  easing: EASE_OUT_CUBIC,
  scale: 0.98,
};
/** How long a size change takes: the description's and the learning
 * pages', a comment thread's (`Ease.move`) and an `ExpansionTile`'s. */
export const EXPAND = {description: 200, thread: 320, tile: 200, review: 220};
