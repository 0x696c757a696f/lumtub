// The dark laid over a part of the window while the lights are off: a press
// on it turns them back on (lib/ui/lights_off.dart `LightsOffLayer`). Screen
// readers and the keyboard use the player's own Lights on button instead.
import {View} from 'nsh';
import {lightsOff} from '../app/lights';
import {lightsOffDim} from '../app/preferences';
import {tint} from './colors';
import {moving} from './tokens';

/** Fills its parent, which must be laid out relative to it. */
export function Dark() {
  return (
    // Mounted either way, so that the opacity has a way to travel.
    <View
      testID="dark"
      accessible={false}
      focusable={false}
      class={moving('transition-opacity duration-250')}
      style={{
        position: 'absolute',
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
        backgroundColor: tint('scrim', lightsOffDim() / 100),
        opacity: lightsOff() ? 1 : 0,
        pointerEvents: lightsOff() ? 'auto' : 'none',
      }}
      onPress={() => lightsOff.set(false)}
    />
  );
}
