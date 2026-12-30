// A two-finger swipe on a touchpad towards the reading direction's end goes
// back, as in browsers, unless a sideways list moved with it (Flutter
// `_swipeEnd` of the app shell).
import type {WheelEvent} from 'nsh';
import {rtl} from './l10n';
import {back, canGoBack} from './nav';

const FAR = 160;
/** Events further apart than this belong to two swipes. */
const APART = 250;

let across = 0;
let down = 0;
let last = 0;
/** Gone back already, or a list took the swipe: nothing more until it ends. */
let spent = false;

/** A sideways list moved: the swipe under way is its own. */
export function sideScrolled() {
  if (Date.now() - last < APART) spent = true;
}

export function wheelBack(e: WheelEvent) {
  // Only a touchpad reports points; a mouse wheel's notches are no swipe.
  if (e.deltaMode !== 'points') return;
  const now = Date.now();
  if (now - last > APART) {
    across = down = 0;
    spent = false;
  }
  last = now;
  across += rtl() ? e.delta.x : -e.delta.x;
  down += e.delta.y;
  if (spent || across <= FAR || Math.abs(down) * 2 >= across) return;
  spent = true;
  if (canGoBack()) back();
}
