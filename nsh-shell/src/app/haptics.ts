// The small taps of the Flutter app's `Haptics` (lib/ui/haptics.dart): a tick
// for a choice, a firmer knock for a long press. Only on a phone or tablet.
import {Haptics} from 'nsh/mobile';
import {touchFirst} from './form';
import {tv} from './tv';

/** A light tick for a pick, a tab or a toggle. */
export function tick() {
  if (touchFirst && !tv()) Haptics.selection();
}

/** A firmer knock when a long press opens a menu. */
export function knock() {
  if (touchFirst && !tv()) Haptics.impact('medium');
}

/** A light knock when holding a finger on the video starts to act. */
export function nudge() {
  if (touchFirst && !tv()) Haptics.impact('light');
}

/** [run], felt as a pick when it is called. */
export function felt<A extends unknown[]>(run: (...args: A) => void) {
  return (...args: A) => {
    tick();
    run(...args);
  };
}
