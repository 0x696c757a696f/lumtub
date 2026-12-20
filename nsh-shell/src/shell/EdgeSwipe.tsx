import {PanResponder, platform, signal, View, windowSize} from 'nsh';
import {back, canGoBack} from '../app/nav';
import {tick} from '../app/haptics';
import {rtl} from '../app/l10n';
import {tv} from '../app/tv';
import {Icon} from '../ui/Icon';

/** A strip down the start edge (the right one right to left): dragging from
 * it across a third of the width (or flicking) goes back, as the iPhone's swipe does (Flutter `EdgeSwipeBack`,
 * iOS only; Android has its own back gesture). */
const STRIP = 20;
const FLICK = 0.7;

/** [along] as a distance toward the end side: back is that way. */
const toward = (along: number) => (rtl() ? -along : along);

export function EdgeSwipe() {
  if (platform.os !== 'ios' || tv()) return null;
  const drag = signal(0);
  const pan = PanResponder.create({
    onStartShouldSetPanResponder: () => canGoBack(),
    onMoveShouldSetPanResponder: () => canGoBack(),
    onPanResponderMove: (_, g) => drag.set(Math.max(0, toward(g.dx))),
    onPanResponderRelease: (_, g) => {
      drag.set(0);
      if (toward(g.dx) > windowSize().width / 3 || toward(g.vx) > FLICK) {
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
          start: 0,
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
            start: Math.min(drag(), 80) - 24,
            top: '50%',
            width: 40,
            height: 40,
            borderRadius: 20,
            transform: rtl() ? [{scaleX: -1}] : undefined,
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
