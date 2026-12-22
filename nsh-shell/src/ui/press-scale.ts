// A card that sinks a little while it is held and springs back when let
// go (lib/ui/press_scale.dart); still while animations are reduced.

import {signal} from 'nsh';
import {motionReduced} from './tokens';

export function pressScale(to: 97 | 94 = 97) {
  const held = signal(false);
  return {
    down: () => held.set(true),
    up: () => held.set(false),
    class: () =>
      motionReduced()
        ? ''
        : `transition-transform duration-120 ease-out ${held() ? (to === 94 ? 'scale-94' : 'scale-97') : ''}`,
  };
}
