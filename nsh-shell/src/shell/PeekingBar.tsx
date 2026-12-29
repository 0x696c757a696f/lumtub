// The top bar in theater mode (lib/ui/app_shell.dart `_PeekingBar`): out of
// sight until the mouse reaches the window's top edge or the search field
// takes the keyboard, gone again once the mouse leaves it and the field is
// left. The video has its room meanwhile.
import {type JSX, signal, untracked, View} from 'nsh';
import {EASE_POINTS} from '../app/motion';
import {Dark, expanding} from '../ui';
import {searchFocused} from './TopBar';

/** The strip along the top edge to reach for it. */
const EDGE = 4;
const SLIDE_MS = 200;

/** [children] in the window's column, or over the page's top while
 * [peeks]. */
export function PeekingBar(props: {peeks: boolean; children: JSX.Element}) {
  const hovered = signal(false);
  const shown = () => hovered() || searchFocused();
  const hover = (on: boolean) => {
    if (untracked(hovered) === on) return;
    if (props.peeks) expanding(SLIDE_MS, EASE_POINTS);
    hovered.set(on);
  };
  return (
    <View
      testID="top-bar"
      onMouseEnter={() => hover(true)}
      onMouseLeave={() => hover(false)}
      style={
        props.peeks
          ? {
              position: 'absolute',
              left: 0,
              top: 0,
              right: 0,
              height: shown() ? undefined : EDGE,
              overflow: 'hidden',
              justifyContent: 'flex-end',
            }
          : undefined
      }
    >
      <View
        style={{
          opacity: props.peeks && !shown() ? 0 : 1,
          pointerEvents: props.peeks && !shown() ? 'none' : 'auto',
        }}
      >
        {props.children}
        <If when={props.peeks}>
          <Dark />
        </If>
      </View>
    </View>
  );
}
