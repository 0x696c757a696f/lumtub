// The items of a list or grid moving to their new places when one leaves,
// instead of jumping there, as the Flutter app's (lib/ui/reflow.dart).

import {LayoutAnimation} from 'nsh';
import {motionReduced} from '../ui/tokens';
import {lowResource} from './looks';

/** `Ease.move` on `Curves.easeInOutCubic`, a card's way. */
export const REFLOW = {
  type: 'bezier' as const,
  bezier: [0.645, 0.045, 0.355, 1] as [number, number, number, number],
  duration: 320,
};

/** Whether items may move to new places at all. */
const still = () => motionReduced() || lowResource();

/** The move of a card that changes rows; none while nothing may move. */
export const reflowTransition = () => (still() ? undefined : REFLOW);

/** Animates the change about to be made: call it just before the list is
 * changed. Nothing moves while motion is reduced. */
export function reflow() {
  if (still()) return;
  LayoutAnimation.configureNext({
    duration: REFLOW.duration,
    update: REFLOW,
    create: {type: 'easeOut', property: 'opacity'},
  });
}
