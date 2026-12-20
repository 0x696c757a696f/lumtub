import {PanResponder, platform, signal, View, windowSize} from 'nsh';
import {back, canGoBack} from '../app/nav';
import {tick} from '../app/haptics';
import {tv} from '../app/tv';
import {Icon} from '../ui/Icon';

/** A strip down the left edge: dragging from it across a third of the width
 * (or flicking) goes back, as the iPhone's swipe does (Flutter `EdgeSwipeBack`,
 * iOS only; Android has its own back gesture). */
const STRIP = 20;
const FLICK = 0.7;

export function EdgeSwipe() {
  if (platform.os !== 'ios' || tv()) return null;
  const drag = signal(0);
  const pan = PanResponder.create({
    onStartShouldSetPanResponder: () => canGoBack(),
    onMoveShouldSetPanResponder: () => canGoBack(),
    onPanResponderMove: (_, g) => drag.set(Math.max(0, g.dx)),
    onPanResponderRelease: (_, g) => {
      drag.set(0);
      if (g.dx > windowSize().width / 3 || g.vx > FLICK) {
        tick();
        back();
      }
    },
    onPanResponderTerminate: () => drag.set(0),
  });
  return (
    <>
      <View
        style={{
          position: 'absolute',
          left: 0,
          top: 0,
          bottom: 0,
          width: STRIP,
        }}
        {...pan.panHandlers}
      />
      <If when={drag() > 0}>
        <View
          class="bg-card"
          style={{
            position: 'absolute',
            pointerEvents: 'none',
            left: Math.min(drag(), 80) - 24,
            top: '50%',
            width: 40,
            height: 40,
            borderRadius: 20,
            alignItems: 'center',
            justifyContent: 'center',
          }}
        >
          <Icon name="arrowLeft" />
        </View>
      </If>
    </>
  );
}
