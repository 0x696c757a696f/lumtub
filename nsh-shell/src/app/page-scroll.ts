// The page's list the scroll keys move (lib/ui/key_scroll.dart).
import {type ListRef, type ScrollRef, windowSize} from 'nsh';

/** The part of the view one page moves. */
const PAGE = 0.85;

let list: ListRef | ScrollRef | undefined;
let top = 0;
let view = 0;

/** What a list or scroll view gives to follow: its ref and its scroll
 * events. */
export function scrollKeys(): {
  ref: (ref: ListRef | ScrollRef) => void;
  onScroll: (e: {offset: {y: number}; size: {height: number}}) => void;
} {
  return {
    ref: ref => {
      list = ref;
      top = 0;
      view = 0;
    },
    onScroll: e => {
      top = e.offset.y;
      view = e.size.height;
    },
  };
}

/** Remembers the list the keys move now, for a page kept under another:
 * calling the result gives them back to it. */
export function keptScrollKeys(): () => void {
  const kept = {list, top, view};
  return () => ({list, top, view} = kept);
}

/** Moves the list by [pages] pages, to its start for -Infinity and its end
 * for Infinity. */
export function scrollPage(pages: number): void {
  if (pages === Infinity) list?.scrollToEnd({animated: true});
  else if (pages === -Infinity) list?.scrollTo({y: 0, animated: true});
  else
    list?.scrollTo({
      // Until the first scroll says how tall the view is, the window is.
      y: Math.max(0, top + pages * PAGE * (view || windowSize().height)),
      animated: true,
    });
}
