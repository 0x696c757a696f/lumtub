// The edge of the column beside the video (what plays next, comments,
// chat), dragged to make the column wider or narrower. How wide it may be
// is Rust's rule (`Preferences.sideWidth`); this only hands it the drag.

import {cleanup, keymap, PanResponder, signal, untracked, View} from 'nsh';
import {Preferences} from 'lumtub-native';
import {rtl, tr} from '../app/l10n';
import {sidePanelWidth, useSidePanelWidth} from '../app/preferences';

/** How far an arrow key moves the edge, in points. */
const KEY_STEP = 16;
/** How wide the strip that takes the pointer is, half of it on each side
 * of the edge. */
const GRIP = 8;

/** How far the edge is being dragged, towards wider. */
const dragged = signal(0);

/** The column's width on a watch page [page] wide, a drag under way
 * included. */
export const sideWidth = (page: number) =>
  Preferences.sideWidth(sidePanelWidth(), dragged(), page);

/** The edge itself, along the column's inner side: dragged with the
 * pointer, moved with the arrow keys while it has the focus. The width is
 * kept when the drag ends, one write for a drag. */
export function SideEdge(props: {page: number}) {
  const keep = () => {
    const width = untracked(() => sideWidth(props.page));
    dragged.set(0);
    useSidePanelWidth(width);
  };
  const step = (by: number) =>
    useSidePanelWidth(
      Preferences.sideWidth(untracked(sidePanelWidth), by, props.page),
    );
  const pan = PanResponder.create({
    onStartShouldSetPanResponder: () => true,
    onPanResponderMove: (_, g) => dragged.set(rtl() ? g.dx : -g.dx),
    onPanResponderRelease: keep,
    onPanResponderTerminate: keep,
  });
  let unbind: (() => void) | undefined;
  const letGo = () => {
    unbind?.();
    unbind = undefined;
  };
  cleanup(letGo);
  // Left makes the column wider where it is on the right.
  const wider = () => (rtl() ? 'right' : 'left');
  const narrower = () => (rtl() ? 'left' : 'right');
  return (
    <View
      {...pan.panHandlers}
      testID="side-edge"
      focusable
      role="adjustable"
      accessibilityLabel={tr('Width of the side column')}
      accessibilityValue={{now: sideWidth(props.page)}}
      accessibilityActions={[{name: 'increment'}, {name: 'decrement'}]}
      onAccessibilityAction={e =>
        step(e.actionName === 'increment' ? KEY_STEP : -KEY_STEP)
      }
      onFocus={() => {
        letGo();
        unbind = keymap.bind({
          [wider()]: () => step(KEY_STEP),
          [narrower()]: () => step(-KEY_STEP),
        });
      }}
      onBlur={letGo}
      class="hover:bg-border active:bg-ring focus-visible:bg-ring"
      style={{
        position: 'absolute',
        top: 0,
        bottom: 0,
        [wider()]: -GRIP / 2,
        width: GRIP,
        cursor: 'col-resize',
      }}
    />
  );
}
