import {
  type JSX,
  PanResponder,
  Scroll,
  type ScrollRef,
  signal,
  untracked,
  View,
  type ViewStyle,
} from 'nsh';
import {touchFirst} from '../app/form';
import {sideScrolled} from '../app/wheel-back';

/** How far the mouse moves before it drags the row rather than presses. */
const DRAG_SLOP = 6;

/** A line scrolling sideways that a mouse moves too (the Flutter app's chip
 * strip): its wheel, which would else move the page around it, and a drag.
 * Only while the content is wider than the room. */
export function SideScroll(props: {
  ref?: (view: ScrollRef) => void;
  fadingEdgeLength?: number;
  onRoom?: (width: number) => void;
  style?: ViewStyle;
  children?: JSX.Element;
}) {
  let view: ScrollRef | undefined;
  const room = signal(0);
  const content = signal(0);
  const overflows = () => content() > room() + 1;
  let at = 0;
  let from = 0;
  const to = (x: number) => {
    at = Math.max(0, Math.min(x, untracked(content) - untracked(room)));
    view?.scrollTo({x: at, animated: false});
  };
  const drag = PanResponder.create({
    onMoveShouldSetPanResponderCapture: (_, g) =>
      !touchFirst && untracked(overflows) && Math.abs(g.dx) > DRAG_SLOP,
    onPanResponderGrant: () => {
      from = at;
    },
    onPanResponderMove: (_, g) => to(from - g.dx),
  });
  return (
    <Scroll
      ref={(v: ScrollRef) => {
        view = v;
        props.ref?.(v);
      }}
      horizontal
      scrollbar={false}
      fadingEdgeLength={props.fadingEdgeLength}
      onScroll={e => {
        sideScrolled();
        at = e.offset.x;
      }}
      onLayout={e => {
        room.set(e.bounds.size.width);
        props.onRoom?.(e.bounds.size.width);
      }}
      style={props.style}
    >
      <View
        {...drag.panHandlers}
        onLayout={e => content.set(e.bounds.size.width)}
        onWheel={
          overflows() ? e => to(at + (e.delta.x || e.delta.y)) : undefined
        }
      >
        {props.children}
      </View>
    </Scroll>
  );
}
