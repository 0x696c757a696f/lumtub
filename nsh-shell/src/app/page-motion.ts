// 页面过渡动画: how a page comes in when the app moves to it, as the
// Flutter app's page transitions builders (lib/ui/theme.dart).
import {
  createMotion,
  Easing,
  type MotionSpec,
  untracked,
  effect,
  type ViewStyle,
} from 'nsh';
import {motionReduced} from '../ui';
import {pageTransition, type PageTransition} from './looks';
import {page} from './nav';

const EASE = Easing.bezier(0.2, 0, 0, 1);

const SPECS: Record<Exclude<PageTransition, 'none'>, MotionSpec> = {
  fade: {
    duration: 300,
    easing: EASE,
    keyframes: {opacity: [0, 1], translateX: [32, 0]},
  },
  zoom: {
    duration: 300,
    easing: EASE,
    keyframes: {opacity: [0, 1], scale: [0.85, 1]},
  },
  slide: {
    duration: 250,
    easing: EASE,
    keyframes: {opacity: [0, 1], translateY: [64, 0]},
  },
  cupertino: {duration: 350, easing: EASE, keyframes: {translateX: [240, 0]}},
};

/** The pages' style: each new page but the watch page comes in with the
 * chosen transition, none while animations are reduced. */
export function usePageMotion(): ViewStyle {
  const m = createMotion();
  let last = untracked(page).name;
  effect(() => {
    const name = page().name;
    const from = last;
    last = name;
    const chosen = untracked(pageTransition);
    if (
      name === from ||
      name === 'watch' ||
      from === 'watch' ||
      chosen === 'none' ||
      untracked(motionReduced)
    )
      return;
    void m.play(SPECS[chosen]);
  });
  return m.style;
}
